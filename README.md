# CPMM Prediction Market - Solana/Anchor

A fully on-chain prediction market built on Solana using the Constant Product Market Maker (CPMM) algorithm (`x * y = k`).

Users can create binary outcome markets (YES/NO), provide liquidity, swap outcome tokens, and redeem winnings after resolution.

## Architecture

### Program Instructions

| Instruction | Description |
|---|---|
| `create_market` | Creates a new prediction market with YES/NO mints, LP mint, and market PDA |
| `mint_tokens` | Deposits USDC and mints equal YES + NO tokens (1:1 backing) |
| `add_liquidity` | Deposits YES + NO tokens into the pool, receives LP tokens |
| `remove_liquidity` | Burns LP tokens, receives proportional YES + NO tokens back |
| `swap_account` | Swaps YES for NO (or vice versa) through the AMM with 2% fee |
| `resolve` | Creator resolves the market after resolution time (YES=1, NO=2) |
| `redeem` | Burns winning tokens and withdraws USDC from the vault |

### PDA Structure (7 PDAs per market)

```
Market PDA        → [b"market", creator, slug]
YES Mint          → [b"yes_mint", market_pda]
NO Mint           → [b"no_mint", market_pda]
LP Mint           → [b"liquidity_mint", market_pda]
USDC Vault        → [b"usdc_vault", market_pda]
Pool YES Account  → [b"pool_yes", market_pda]
Pool NO Account   → [b"pool_no", market_pda]
```

### AMM Math

- **Swap**: `x * y = k` with 2% fee deducted before calculation
- **Slippage protection**: `min_amount_out` parameter on swaps
- **LP mint (first provider)**: `sqrt(yes_amount * no_amount)`
- **LP mint (subsequent)**: `min(yes * supply / poolYes, no * supply / poolNo)`
- **LP redeem**: `lp_amount * pool_balance / total_supply` (proportional)
- **Price**: `YES_price = NO_reserve / (YES_reserve + NO_reserve)` (always sums to 1)

### Security

- Checked math on all arithmetic (overflow protection)
- Zero amount guards on all instructions
- Market resolution time enforcement
- Creator-only resolution
- PDA seed validation on all accounts
- Slippage tolerance on swaps

## Tech Stack

- **Solana** with **Anchor 0.31.1**
- **anchor-spl 0.31.1** for SPL Token interactions
- **num-integer** for integer square root
- **TypeScript** tests with Mocha

## Build & Test

```bash
# Install dependencies
yarn install

# Fix blake3 edition2024 issue (if on Rust < 1.85)
cargo update -p blake3 --precise 1.8.1

# Build
anchor build

# Test (starts local validator automatically)
anchor test
```

### Test Flow

```
create_market → mint_tokens(100M) → add_liquidity(50M/50M) → remove_liquidity(25M LP)
→ swap(10M YES→NO, 2% fee) → resolve(YES wins) → redeem(winning tokens → USDC)
```

All 7 tests passing.

## What I Learned Building This

- PDA design patterns for complex multi-account Solana programs
- CPI (Cross-Program Invocation) with PDA signers for token operations
- CPMM mechanics: constant product invariant, fee integration, slippage protection
- LP token lifecycle: minting proportional shares, burning for withdrawal
- Anchor account validation, seed constraints, and `init_if_needed`
- On-chain math: checked arithmetic, integer sqrt, avoiding overflow in u64
