# AIRZK terminal quick reference

## Launch

```bash
cargo run --release -p zkvm-cli --bin airzk
```

The interactive shell starts when no subcommand is supplied. The original
`zkvm` executable and direct subcommands remain supported.

## Commands

| Command | Action |
| --- | --- |
| `demo` | Execute a sample program, generate a real STARK proof, verify it, and reject tampered claims |
| `run <file.zkasm>` | Execute a program and display its result |
| `prove <file.zkasm> [out.proof]` | Generate a proof and save it |
| `verify <file.zkasm> <proof>` | Independently verify a saved proof against the program |
| `air` | Display the actual trace layout and AIR profile |
| `bench` | Measure one local prove and verify sample; not a benchmark suite |
| `clear` | Clear the terminal |
| `quit` | Exit |

## Presentation sequence

For a short demo recording:

1. Launch `airzk` and let the BIOS profile appear.
2. Type `demo`.
3. Show the measured proof duration and serialized proof size.
4. Show successful verification of the original claim.
5. Show rejection of a modified result and modified program selectors.
6. Point out that on-chain attestation is deliberately not submitted by this local
   demo. The current contract path uses a trusted off-chain attester bridge.

## Profile values and trust boundaries

The terminal reports the values used by this repository:

- Winterfell 0.13.1.
- Winterfell's 128-bit `f128` prime field.
- 18 trace columns: accumulator, seven opcode selectors, operand, active flag,
  four register selectors, and four register values.
- Five transition constraints: one accumulator transition and four register
  transitions.
- Thirteen public values asserted per trace row.
- 32 FRI queries and an 8x blowup factor.
- A verifier-owned minimum of 95 bits of Winterfell conjectured security.

These are configuration facts, not an external security audit. The VM is a
restricted public-input computation system. The verifier re-executes the public
program to derive public inputs; this is not private-witness zero knowledge.
The Ethereum attestation bridge trusts a designated off-chain attester and is
not an EVM-native STARK verifier. See [THREAT_MODEL.md](THREAT_MODEL.md) and
[ONCHAIN_VERIFIER.md](ONCHAIN_VERIFIER.md).
