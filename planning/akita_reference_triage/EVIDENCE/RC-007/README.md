# Evidence for RC-007 — InferenceNetwork INFERENCE_ATTESTATION_MBR port constant is 31_700 instead of 34_900

- **Lane(s):** L3c
- **Affected entries (1):** 31
- **Classification:** TRUE parity defect — hand-written port constant
- **Owner:** tests/puya_parity/akita_social_other/common.rs:135 (should match reference ATTESTATION_MBR = 34_900)
- **Confidence:** High

## Root cause

The Rust port's `INFERENCE_ATTESTATION_MBR` is 31_700 (omits +8 for the `kind` uint64). The test pays the reference `ATTESTATION_MBR` 34_900; `setAttestation` requires 31_700 and `require_storage_payment` rejects the exact payment with `ERR:errInbp` at pc=4920. Update the constant to 34_900.

## Evidence index

- EVIDENCE/L3c-misc-logic-eval/block31-inference-attestation-mbr.md
- L7 shared signature S-07

## Minimal reproduction

```bash
flock /tmp/akita-localnet.lock python3 tests/puya_parity/run_akita_reference_tests.py --skip-overlay --skip-build smart_contracts/inference/inference.e2e.spec.ts -t "the owner can publish an attestation"
```

Cross-links: None outside L3c.
