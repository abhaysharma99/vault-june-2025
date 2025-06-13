# Collateral Vault Management System

A high-performance, secure collateral vault management system for a decentralized perpetual futures exchange built on Solana. This system enables non-custodial trading by securely holding user collateral (USDT) in program-controlled vaults with support for deposits, withdrawals, and cross-program invocations.

## Features

### Core Functionality
- **PDA-based Vaults**: Each user has a unique vault controlled by the program
- **SPL Token Integration**: Native support for USDT and other SPL tokens
- **Atomic Operations**: All state changes are atomic to prevent race conditions
- **CPI Support**: Authorized programs can lock/unlock collateral for trading
- **High Performance**: Designed to support 1000+ concurrent users
- **Event Emissions**: Comprehensive event logging for off-chain indexing

### Security Features
- **Authority Checks**: Only vault owners can withdraw funds
- **Program Authorization**: Only whitelisted programs can lock/unlock collateral
- **Overflow/Underflow Protection**: Safe arithmetic operations throughout
- **Pause Mechanism**: Admin can pause vaults in emergency situations
- **Minimum Deposit**: Prevents dust attacks and ensures economic viability

## Architecture

### Account Structures

#### CollateralVault
- Stores user collateral information
- Tracks total, locked, and available balances
- Maintains deposit/withdrawal history
- PDA derived from: `[b"vault", user_pubkey]`

#### VaultAuthority
- Global authority account for the protocol
- Maintains list of authorized programs
- Controls admin functions
- PDA derived from: `[b"vault_authority"]`

### Instructions

1. **initialize_authority**: One-time setup to create the global authority
2. **initialize_vault**: Creates a new user vault
3. **deposit**: Transfers USDT from user wallet to vault
4. **withdraw**: Transfers USDT from vault to user wallet
5. **lock_collateral**: Locks collateral for trading (CPI only)
6. **unlock_collateral**: Releases locked collateral (CPI only)
7. **transfer_collateral**: Internal transfer between vaults
8. **pause_vault/unpause_vault**: Emergency admin functions

## Getting Started

### Prerequisites
- Rust 1.75+
- Solana CLI tools
- Anchor framework 0.31+
- Node.js 18+

### Installation

1. Clone the repository:
```bash
cd collateral_vault
```

2. Install dependencies:
```bash
yarn install
```

3. Build the program:
```bash
anchor build
```

4. Run tests:
```bash
anchor test
```

## Usage

### Initialize Authority (Admin Only)
```typescript
await program.methods
  .initializeAuthority([authorizedProgramPubkey])
  .accounts({
    admin: adminKeypair.publicKey,
    vaultAuthority: vaultAuthorityPDA,
    systemProgram: SystemProgram.programId,
  })
  .signers([adminKeypair])
  .rpc();
```

### Initialize User Vault
```typescript
await program.methods
  .initializeVault()
  .accounts({
    user: userKeypair.publicKey,
    vault: vaultPDA,
    usdtMint: usdtMintPubkey,
    vaultTokenAccount: vaultTokenAccountPDA,
    associatedTokenProgram: ASSOCIATED_TOKEN_PROGRAM_ID,
    tokenProgram: TOKEN_PROGRAM_ID,
    systemProgram: SystemProgram.programId,
  })
  .signers([userKeypair])
  .rpc();
```

### Deposit Collateral
```typescript
await program.methods
  .deposit(new BN(amount))
  .accounts({
    user: userKeypair.publicKey,
    vault: vaultPDA,
    userTokenAccount: userTokenAccount,
    vaultTokenAccount: vaultTokenAccount,
    tokenProgram: TOKEN_PROGRAM_ID,
  })
  .signers([userKeypair])
  .rpc();
```

### Cross-Program Invocation (CPI)
```rust
// From an authorized trading program
let cpi_accounts = LockCollateral {
    caller_program: ctx.accounts.trading_program.to_account_info(),
    vault: ctx.accounts.user_vault.to_account_info(),
    vault_owner: ctx.accounts.user.to_account_info(),
    vault_authority: ctx.accounts.vault_authority.to_account_info(),
};

let cpi_ctx = CpiContext::new(
    ctx.accounts.vault_program.to_account_info(),
    cpi_accounts,
);

collateral_vault::cpi::lock_collateral(cpi_ctx, amount)?;
```

## Performance Specifications

- **Transaction Speed**: < 2 seconds for deposits/withdrawals
- **Query Speed**: < 50ms for balance queries
- **Throughput**: 100+ operations per second
- **Scalability**: Support for 10,000+ concurrent vaults

## Security Considerations

1. **Private Key Management**: Never expose private keys
2. **Authority Management**: Carefully manage authorized programs
3. **Upgrade Authority**: Consider making program immutable in production
4. **Audit Trail**: Monitor events for suspicious activity
5. **Rate Limiting**: Implement off-chain rate limiting for additional security

## Testing

The test suite includes:
- Unit tests for all instructions
- Integration tests for SPL token transfers
- CPI simulation tests
- Security tests for unauthorized access
- Edge case handling (overflow, underflow, etc.)

Run tests with:
```bash
anchor test
```

## Deployment

1. Update program ID in `Anchor.toml` and `lib.rs`
2. Build the program: `anchor build`
3. Deploy to devnet: `anchor deploy --provider.cluster devnet`
4. Initialize authority account
5. Verify deployment with `anchor verify`

## Future Enhancements

### Multi-Signature Support
- Implement multi-sig vaults for institutional users
- Time-locked withdrawals for additional security

### Yield Integration
- Integrate with Solana lending protocols
- Auto-compound idle collateral
- Risk-adjusted yield strategies

### Advanced Features
- Vault delegation for managed accounts
- Withdrawal whitelisting
- Emergency recovery mechanisms
- Cross-chain bridge support

## License

This project is licensed under the MIT License.

## Contributing

1. Fork the repository
2. Create your feature branch
3. Commit your changes
4. Push to the branch
5. Create a Pull Request

## Support

For questions and support, please open an issue in the repository.

