#![no_std]

use avm_sdk::{Address, FixedArray, GlobalState, contract, global, method, tx};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

type Row = FixedArray<u8, 3>;
type Game = FixedArray<Row, 3>;
type Move = (u64, u64);

const EMPTY: u8 = 0;
const HOST: u8 = 1;
const CHALLENGER: u8 = 2;
const DRAW: u8 = 3;

#[contract]
pub struct TicTacToeContract {
    pub challenger: GlobalState<Address>,
    pub winner: GlobalState<u8>,
    pub host: GlobalState<Address>,
    pub game: GlobalState<Game>,
    pub turns: GlobalState<u64>,
}

#[contract]
impl TicTacToeContract {
    #[method(create = "allow", abi = "new_game((uint64,uint64))void")]
    pub fn new_game(&mut self, mv: Move) {
        if tx::application_id() != 0 {
            if self.challenger.exists() {
                avm_sdk::assert(self.winner.exists());
            }
            self.challenger.delete();
            self.winner.delete();
        }
        self.host.set(tx::sender());
        let mut board = Game::zeroed();
        let (column, row) = mv;
        avm_sdk::assert(column < 3 && row < 3);
        let mut r = board.get(row);
        r.set(column, HOST);
        board.set(row, r);
        self.game.set(board);
        self.turns.set(0);
    }

    #[method(abi = "join_game((uint64,uint64))void")]
    pub fn join_game(&mut self, mv: Move) {
        avm_sdk::assert(!self.challenger.exists());
        self.challenger.set(tx::sender());
        self.make_move(CHALLENGER, mv);
    }

    #[method]
    pub fn whose_turn(&self) -> u8 {
        if self.turns.get() % 2 != 0 {
            HOST
        } else {
            CHALLENGER
        }
    }

    #[method(abi = "play((uint64,uint64))void")]
    pub fn play(&mut self, mv: Move) {
        avm_sdk::assert(!self.winner.exists());
        let player = if self.turns.get() % 2 != 0 {
            avm_sdk::assert(tx::sender() == self.host.get());
            HOST
        } else {
            let expected = self.challenger.get_or(global::zero_address());
            avm_sdk::assert(tx::sender() == expected);
            CHALLENGER
        };
        self.make_move(player, mv);
    }

    fn make_move(&self, player: u8, mv: Move) {
        let (column, row) = mv;
        avm_sdk::assert(column < 3 && row < 3);
        let mut board = self.game.get();
        let mut r = board.get(row);
        avm_sdk::assert(r.get(column) == EMPTY);
        r.set(column, player);
        board.set(row, r);
        self.game.set(board);
        let turns = self.turns.get() + 1;
        self.turns.set(turns);
        if self.did_win(player, column, row) {
            self.winner.set(player);
        } else if turns == 9 {
            self.winner.set(DRAW);
        }
    }

    fn did_win(&self, player: u8, column: u64, row: u64) -> bool {
        let g = self.game.get();
        let r = g.get(row);
        if r.get(0) == r.get(1) && r.get(1) == r.get(2) {
            return true;
        }
        let c0 = g.get(0).get(column);
        let c1 = g.get(1).get(column);
        let c2 = g.get(2).get(column);
        if c0 == c1 && c1 == c2 {
            return true;
        }
        if player == g.get(1).get(1) {
            if g.get(0).get(0) == player && player == g.get(2).get(2) {
                return true;
            }
            if g.get(0).get(2) == player && player == g.get(2).get(0) {
                return true;
            }
        }
        false
    }
}
