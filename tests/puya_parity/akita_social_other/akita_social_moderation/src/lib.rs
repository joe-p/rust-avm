//! Port of Akita's `AkitaSocialModeration` (`social/moderation.algo.ts`).

#![no_std]
#![allow(non_snake_case)]

use avm_sdk::arc4;
use avm_sdk::{Address, AppId, BoxMap, FixedBytes, GlobalState, String, global, tx};

#[path = "../../common.rs"]
mod common;
use common::*;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    avm_sdk::abort()
}

#[avm_sdk::contract(
    name = "AkitaSocialModeration",
    state_totals(global_bytes = 1, global_uints = 1, local_bytes = 0, local_uints = 0)
)]
pub struct AkitaSocialModeration {
    #[state(key = "version")]
    version: GlobalState<String>,
    #[state(key = "akita_dao")]
    akitaDAO: GlobalState<u64>,

    #[state(key_prefix = "d")]
    moderators: BoxMap<Address, u64>,
    #[state(key_prefix = "n")]
    banned: BoxMap<Address, u64>,
    #[state(key_prefix = "a")]
    actions: BoxMap<u64, Action>,
    #[state(key_prefix = "k")]
    activity: BoxMap<Address, ModeratorActivity>,
}

#[avm_sdk::contract(name = "AkitaSocialModeration")]
impl AkitaSocialModeration {
    fn recordAction(&self, effect: u64) {
        let now = global::latest_timestamp();
        self.moderators.set(tx::sender(), now);
        if effect == MODERATION_EFFECT_NONE {
            return;
        }

        let epoch = now / MODERATOR_ACTIVITY_EPOCH;
        let mut actions: u64 = 0;
        let mut previousActions: u64 = 0;
        if self.activity.exists(tx::sender()) {
            let last = self.activity.get(tx::sender());
            if last.epoch == epoch {
                actions = last.actions;
                previousActions = last.previousActions;
            } else if last.epoch + 1 == epoch {
                previousActions = last.actions;
            }
        }
        if effect == MODERATION_EFFECT_FORWARD {
            actions += 1;
        } else if actions > 0 {
            actions -= 1;
        }
        self.activity.set(
            tx::sender(),
            ModeratorActivity {
                epoch,
                actions,
                previousActions,
            },
        );
    }

    fn applyModeration(
        &self,
        r#ref: FixedBytes<32>,
        updateFlagged: bool,
        flaggedValue: bool,
        flagsValue: u64,
        updateFlags: bool,
    ) -> u64 {
        let social = get_akita_social_app_list(self.akitaDAO.value()).social;
        let post = arc4::abi_call_ret::<_, PostValue>(
            AppId(social),
            SEL_SOCIAL_GET_POST,
            (r#ref,),
        );

        let nextFlagged = if updateFlagged {
            flaggedValue
        } else {
            post.againstContentPolicy
        };
        let nextFlags = if updateFlags {
            flagsValue
        } else {
            post.moderatorFlags
        };

        arc4::abi_call_3(
            AppId(social),
            SEL_SOCIAL_SET_POST_MODERATION,
            r#ref,
            nextFlagged,
            nextFlags,
        );

        if updateFlagged && nextFlagged != post.againstContentPolicy {
            return if nextFlagged {
                MODERATION_EFFECT_FORWARD
            } else {
                MODERATION_EFFECT_REVERSAL
            };
        }
        if updateFlags && (nextFlags == 0) != (post.moderatorFlags == 0) {
            return if nextFlags != 0 {
                MODERATION_EFFECT_FORWARD
            } else {
                MODERATION_EFFECT_REVERSAL
            };
        }
        MODERATION_EFFECT_NONE
    }

    #[avm_sdk::method(create = "require")]
    pub fn create(&self, version: String, akitaDAO: u64) {
        self.version.set(version);
        self.akitaDAO.set(akitaDAO);
    }

    #[avm_sdk::method]
    pub fn addModerator(&self, address: Address) {
        avm_sdk::logged_assert!(
            tx::sender() == get_akita_dao_wallet_address(self.akitaDAO.value()),
            "errNdao"
        );
        avm_sdk::logged_assert!(!self.moderators.exists(address), "errEmod");
        let _ = self.moderators.box_at(address).create();
        let _ = self.activity.box_at(address).create();
    }

    #[avm_sdk::method]
    pub fn removeModerator(&self, address: Address) {
        avm_sdk::logged_assert!(
            tx::sender() == get_akita_dao_wallet_address(self.akitaDAO.value()),
            "errNdao"
        );
        avm_sdk::logged_assert!(self.moderators.exists(address), "errNmod");
        self.moderators.delete(address);
        self.activity.delete(address);
    }

    #[avm_sdk::method]
    pub fn ban(&self, address: Address, expiration: u64) {
        avm_sdk::logged_assert!(self.moderators.exists(tx::sender()), "errNmod");
        avm_sdk::logged_assert!(!self.banned.exists(address), "errEban");
        avm_sdk::logged_assert!(
            expiration > global::latest_timestamp(),
            "errBnxp"
        );
        avm_sdk::logged_assert!(!self.moderators.exists(address), "errBmod");
        self.banned.set(address, expiration);
        self.recordAction(MODERATION_EFFECT_FORWARD);
    }

    #[avm_sdk::method]
    pub fn unban(&self, address: Address) {
        avm_sdk::logged_assert!(self.moderators.exists(tx::sender()), "errNmod");
        avm_sdk::logged_assert!(self.banned.exists(address), "errNban");
        self.banned.delete(address);
        self.recordAction(MODERATION_EFFECT_REVERSAL);
    }

    #[avm_sdk::method]
    pub fn flagPost(&self, r#ref: FixedBytes<32>) {
        avm_sdk::logged_assert!(self.moderators.exists(tx::sender()), "errNmod");
        let effect = self.applyModeration(r#ref, true, true, 0, false);
        self.recordAction(effect);
    }

    #[avm_sdk::method]
    pub fn unflagPost(&self, r#ref: FixedBytes<32>) {
        avm_sdk::logged_assert!(self.moderators.exists(tx::sender()), "errNmod");
        let effect = self.applyModeration(r#ref, true, false, 0, false);
        self.recordAction(effect);
    }

    #[avm_sdk::method]
    pub fn setModeratorContentFlags(&self, r#ref: FixedBytes<32>, flags: u64) {
        avm_sdk::logged_assert!(self.moderators.exists(tx::sender()), "errNmod");
        let effect = self.applyModeration(r#ref, false, false, flags, true);
        self.recordAction(effect);
    }

    #[avm_sdk::method]
    pub fn addAction(&self, actionAppID: u64, content: FixedBytes<36>) {
        avm_sdk::logged_assert!(
            tx::sender() == get_akita_dao_wallet_address(self.akitaDAO.value()),
            "errNdao"
        );
        avm_sdk::logged_assert!(!self.actions.exists(actionAppID), "errEact");
        self.actions.set(actionAppID, Action { content });
    }

    #[avm_sdk::method]
    pub fn removeAction(&self, actionAppID: u64) {
        avm_sdk::logged_assert!(
            tx::sender() == get_akita_dao_wallet_address(self.akitaDAO.value()),
            "errNdao"
        );
        avm_sdk::logged_assert!(self.actions.exists(actionAppID), "errEact");
        self.actions.delete(actionAppID);
    }

    #[avm_sdk::method(readonly)]
    pub fn isBanned(&self, account: Address) -> bool {
        self.banned.exists(account)
            && self.banned.get(account) > global::latest_timestamp()
    }

    #[avm_sdk::method(readonly)]
    pub fn isModerator(&self, account: Address) -> bool {
        self.moderators.exists(account)
    }

    #[avm_sdk::method(readonly)]
    pub fn moderatorMeta(&self, user: Address) -> ObjectAED1FA93 {
        if self.moderators.exists(user) {
            return ObjectAED1FA93 {
                exists: true,
                lastActive: self.moderators.get(user),
            };
        }
        ObjectAED1FA93 {
            exists: false,
            lastActive: 0,
        }
    }

    #[avm_sdk::method(readonly)]
    pub fn moderatorActivity(&self, user: Address) -> ModeratorActivityInfo {
        let epoch = global::latest_timestamp() / MODERATOR_ACTIVITY_EPOCH;
        if !self.moderators.exists(user) {
            return ModeratorActivityInfo {
                exists: false,
                lastActive: 0,
                epoch,
                actions: 0,
                previousActions: 0,
            };
        }

        let mut actions: u64 = 0;
        let mut previousActions: u64 = 0;
        if self.activity.exists(user) {
            let record = self.activity.get(user);
            if record.epoch == epoch {
                actions = record.actions;
                previousActions = record.previousActions;
            } else if record.epoch + 1 == epoch {
                previousActions = record.actions;
            }
        }
        ModeratorActivityInfo {
            exists: true,
            lastActive: self.moderators.get(user),
            epoch,
            actions,
            previousActions,
        }
    }

    #[avm_sdk::method(allow_actions = ["UpdateApplication"])]
    pub fn update(&self, newVersion: String) {
        let dao = self.akitaDAO.value();
        avm_sdk::logged_assert!(
            tx::sender() == get_akita_dao_wallet_address(dao),
            "errNdao"
        );
        let update_plugin = get_plugin_app_list(dao).update;
        avm_sdk::logged_assert!(
            global::caller_application_id().0 == update_plugin,
            "errIupg"
        );
        self.version.set(newVersion);
    }

    #[avm_sdk::method]
    pub fn updateAkitaDAO(&self, akitaDAO: u64) {
        avm_sdk::logged_assert!(
            tx::sender() == get_akita_dao_wallet_address(self.akitaDAO.value()),
            "errNdao"
        );
        self.akitaDAO.set(akitaDAO);
    }

    #[avm_sdk::method]
    pub fn opUp(&self) {}
}
