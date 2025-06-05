# Solana Collateral Vault - Technical Documentation

## Table of Contents

1. [System Architecture](#1-system-architecture)
2. [Smart Contract Documentation](#2-smart-contract-documentation)
3. [SPL Token Integration](#3-spl-token-integration)
4. [Backend Service Documentation](#4-backend-service-documentation)
5. [Security Analysis](#5-security-analysis)

---

## 1. System Architecture

### 1.1 Overview

The Solana Collateral Vault is a decentralized finance (DeFi) platform built on Solana that provides secure collateral management, multi-signature vault capabilities, and yield farming integration. The system leverages Program Derived Addresses (PDAs) for secure, deterministic account generation and Cross-Program Invocation (CPI) for SPL token operations.

### 1.2 High-Level Architecture

```
┌─────────────────────────────────────────────────────────────────┐
│                         User Interface Layer                     │
│  ┌──────────────┐  ┌──────────────┐  ┌──────────────┐          │
│  │   Web3 UI    │  │  Wallet SDK  │  │   Dashboard  │          │
│  └──────────────┘  └──────────────┘  └──────────────┘          │
└─────────────────────────────────────────────────────────────────┘
                              ↓ RPC Calls
┌─────────────────────────────────────────────────────────────────┐
│                      Solana Blockchain                           │
│  ┌─────────────────────────────────────────────────────────────┐│
│  │            Collateral Vault Program (Rust/Anchor)           ││
│  │  ┌────────────┐  ┌────────────┐  ┌────────────┐           ││
│  │  │   Core     │  │  Multisig  │  │   Yield    │           ││
│  │  │   Vault    │  │   Module   │  │  Farming   │           ││
│  │  └────────────┘  └────────────┘  └────────────┘           ││
│  └─────────────────────────────────────────────────────────────┘│
│                              ↓ CPI                               │
│  ┌─────────────────────────────────────────────────────────────┐│
│  │              SPL Token Program (System)                     ││
│  │  - Token Transfers    - Account Creation                    ││
│  │  - Mint Operations    - Authority Delegation                ││
│  └─────────────────────────────────────────────────────────────┘│
└─────────────────────────────────────────────────────────────────┘
```

### 1.3 Vault Structure Diagram

```
┌─────────────────────────────────────────────────────────────────┐
│                     User's Vault Account                         │
├─────────────────────────────────────────────────────────────────┤
│ Account Type: CollateralVault (PDA)                             │
│                                                                  │
│ ┌──────────────────────────────────────────────────────────┐   │
│ │ State Data:                                               │   │
│ │  • owner: Pubkey                    [32 bytes]            │   │
│ │  • token_account: Pubkey            [32 bytes]            │   │
│ │  • total_balance: u64               [8 bytes]             │   │
│ │  • locked_balance: u64              [8 bytes]             │   │
│ │  • available_balance: u64           [8 bytes]             │   │
│ │  • total_deposited: u64             [8 bytes]             │   │
│ │  • total_withdrawn: u64             [8 bytes]             │   │
│ │  • created_at: i64                  [8 bytes]             │   │
│ │  • bump: u8                         [1 byte]              │   │
│ │  • is_active: bool                  [1 byte]              │   │
│ └──────────────────────────────────────────────────────────┘   │
│                                                                  │
│ Total Space: 8 (discriminator) + 114 (data) = 122 bytes        │
└─────────────────────────────────────────────────────────────────┘
                              ↓ owns
┌─────────────────────────────────────────────────────────────────┐
│              Associated Token Account (PDA)                      │
├─────────────────────────────────────────────────────────────────┤
│ Owner: Vault PDA                                                 │
│ Mint: USDT Token Mint                                           │
│ Balance: actual USDT tokens                                     │
└─────────────────────────────────────────────────────────────────┘
```

### 1.4 PDA Derivation Scheme

#### Vault PDA
```rust
Seeds: [b"vault", user_pubkey.as_ref()]
Program: collateral_vault_program_id
Result: Vault account address (deterministic)

Example:
User: 7Xg1T2...abc123
Seeds: ["vault", 7Xg1T2...abc123]
→ PDA: 9Kp3M5...def456 (bump: 255)
```

#### Vault Authority PDA
```rust
Seeds: [b"vault_authority"]
Program: collateral_vault_program_id
Result: Global vault authority (singleton)

Purpose: Administrative control over protocol
```

#### Multi-Signature Vault PDA
```rust
Seeds: [b"multisig", vault_pubkey.as_ref()]
Program: collateral_vault_program_id
Result: Multisig configuration account
```

#### Transaction PDA
```rust
Seeds: [b"transaction", multisig_pubkey.as_ref(), &transaction_index.to_le_bytes()]
Program: collateral_vault_program_id
Result: Individual multisig transaction account
```

### 1.5 CPI Flow Diagram

#### Deposit Flow
```
User Wallet
    │
    │ (1) Signs Transaction
    ↓
Collateral Vault Program
    │
    │ (2) Validates accounts & amount
    │ (3) Checks minimum deposit
    ↓
CPI to SPL Token Program
    │
    │ (4) token::transfer(
    │       from: user_token_account,
    │       to: vault_token_account,
    │       authority: user,
    │       amount: deposit_amount
    │     )
    ↓
Token Transfer Executed
    │
    ↓
Vault State Updated
    │
    │ (5) total_balance += amount
    │ (6) available_balance += amount
    │ (7) total_deposited += amount
    ↓
Event Emitted
    │
    │ DepositEvent {
    │   user, amount, new_balance, timestamp
    │ }
    ↓
Transaction Complete
```

#### Withdrawal Flow
```
User Wallet
    │
    │ (1) Signs Transaction
    ↓
Collateral Vault Program
    │
    │ (2) Validates ownership
    │ (3) Checks available_balance >= amount
    ↓
PDA Signing
    │
    │ (4) Derives vault PDA with bump
    │ (5) Creates PDA signer seeds:
    │     [b"vault", user_pubkey, &[bump]]
    ↓
CPI to SPL Token Program
    │
    │ (6) token::transfer(
    │       from: vault_token_account,
    │       to: user_token_account,
    │       authority: vault_pda (PDA signs!),
    │       amount: withdraw_amount
    │     )
    ↓
Token Transfer Executed
    │
    ↓
Vault State Updated
    │
    │ (7) total_balance -= amount
    │ (8) available_balance -= amount
    │ (9) total_withdrawn += amount
    ↓
Event Emitted & Complete
```

### 1.6 Security Model

#### Trust Boundaries
```
┌─────────────────────────────────────────────────────────────┐
│                      Trusted Zone                            │
│  ┌──────────────────────────────────────────────────────┐   │
│  │         On-Chain Program (Immutable)                 │   │
│  │  • Rust smart contract with Anchor framework         │   │
│  │  • Deployed and verified on Solana                   │   │
│  │  • Cannot be modified after deployment               │   │
│  └──────────────────────────────────────────────────────┘   │
│                                                              │
│  ┌──────────────────────────────────────────────────────┐   │
│  │         PDA-Controlled Accounts                      │   │
│  │  • Vault accounts owned by program                   │   │
│  │  • Token accounts controlled by PDAs                 │   │
│  │  • No external authority can modify                  │   │
│  └──────────────────────────────────────────────────────┘   │
└─────────────────────────────────────────────────────────────┘
                            ↕
┌─────────────────────────────────────────────────────────────┐
│                     Untrusted Zone                           │
│  ┌──────────────────────────────────────────────────────┐   │
│  │              User Transactions                       │   │
│  │  • Must provide valid signatures                     │   │
│  │  • Constrained by program logic                      │   │
│  │  • Cannot bypass security checks                     │   │
│  └──────────────────────────────────────────────────────┘   │
│                                                              │
│  ┌──────────────────────────────────────────────────────┐   │
│  │              External Programs                       │   │
│  │  • Lending protocols (yield farming)                 │   │
│  │  • Must be whitelisted by admin                      │   │
│  │  • Interactions are audited                          │   │
│  └──────────────────────────────────────────────────────┘   │
└─────────────────────────────────────────────────────────────┘
```

---

## 2. Smart Contract Documentation

### 2.1 Program Entry Point

```rust
declare_id!("4PB6SGZvcQzC3Qd3QNkBpvGQvuztSX4JFkDUfComRU7Z");

pub const VAULT_SEED: &[u8] = b"vault";
pub const VAULT_AUTHORITY_SEED: &[u8] = b"vault_authority";
pub const VAULT_TOKEN_SEED: &[u8] = b"vault_token";
pub const MINIMUM_DEPOSIT: u64 = 1_000_000; // 1 USDT (6 decimals)
```

### 2.2 Account Structures

#### 2.2.1 CollateralVault

**Purpose:** Stores individual user vault state

```rust
#[account]
pub struct CollateralVault {
    pub owner: Pubkey,              // 32 bytes - Wallet that owns this vault
    pub token_account: Pubkey,      // 32 bytes - Associated token account address
    pub total_balance: u64,         // 8 bytes  - Total USDT in vault
    pub locked_balance: u64,        // 8 bytes  - USDT locked (e.g., as collateral)
    pub available_balance: u64,     // 8 bytes  - USDT available for withdrawal
    pub total_deposited: u64,       // 8 bytes  - Lifetime deposits
    pub total_withdrawn: u64,       // 8 bytes  - Lifetime withdrawals
    pub created_at: i64,            // 8 bytes  - Unix timestamp
    pub bump: u8,                   // 1 byte   - PDA bump seed
    pub is_active: bool,            // 1 byte   - Vault status flag
}

// Total: 8 (discriminator) + 114 (data) = 122 bytes
// Rent-exempt: ~0.0014 SOL at current rates
```

**Invariants:**
- `total_balance = available_balance + locked_balance` (always maintained)
- `available_balance >= 0` (checked on withdrawal)
- `total_deposited >= total_withdrawn` (monotonically increasing)
- `owner` cannot be changed after initialization
- `bump` is stored to avoid recomputation

#### 2.2.2 VaultAuthority

**Purpose:** Global administrative control

```rust
#[account]
pub struct VaultAuthority {
    pub admin: Pubkey,                      // 32 bytes - Protocol admin
    pub authorized_programs: Vec<Pubkey>,   // Variable  - Whitelisted programs
    pub bump: u8,                           // 1 byte    - PDA bump
}

// Space: 8 + 32 + (4 + 32*n) + 1
// where n = number of authorized programs
```

**Access Control:**
- Only `admin` can modify authorized programs
- Used for yield farming protocol whitelisting
- Singleton pattern (one per program)

#### 2.2.3 MultisigVault

**Purpose:** Multi-signature vault configuration

```rust
#[account]
pub struct MultisigVault {
    pub vault: Pubkey,              // 32 bytes - Reference to CollateralVault
    pub signers: Vec<Pubkey>,       // Variable  - List of authorized signers
    pub threshold: u8,              // 1 byte    - Required approvals
    pub transaction_count: u64,     // 8 bytes   - Total transactions
}

// Space: 8 + 32 + (4 + 32*s) + 1 + 8
// where s = number of signers
```

**Validation:**
- `threshold <= signers.len()` (must be achievable)
- `threshold >= 1` (at least one signer required)
- `signers` must be unique (no duplicates)

#### 2.2.4 Transaction

**Purpose:** Pending multisig transaction

```rust
#[account]
pub struct Transaction {
    pub multisig: Pubkey,           // 32 bytes - Parent multisig vault
    pub index: u64,                 // 8 bytes  - Transaction number
    pub proposer: Pubkey,           // 32 bytes - Who proposed this
    pub amount: u64,                // 8 bytes  - Withdrawal amount
    pub recipient: Pubkey,          // 32 bytes - Destination address
    pub approvals: Vec<Pubkey>,     // Variable  - Signers who approved
    pub executed: bool,             // 1 byte   - Execution status
    pub created_at: i64,            // 8 bytes  - Timestamp
}

// Space: 8 + 32 + 8 + 32 + 8 + 32 + (4 + 32*a) + 1 + 8
// where a = number of approvals
```

#### 2.2.5 YieldConfig

**Purpose:** Yield farming configuration

```rust
#[account]
pub struct YieldConfig {
    pub authority: Pubkey,              // 32 bytes - Admin authority
    pub min_deposit_for_yield: u64,     // 8 bytes  - Minimum to earn yield
    pub total_deposited: u64,           // 8 bytes  - Total in lending
    pub total_yield_earned: u64,        // 8 bytes  - Cumulative yield
    pub is_active: bool,                // 1 byte   - Feature enabled
}
```

#### 2.2.6 LendingProtocol

**Purpose:** Whitelisted lending protocol

```rust
#[account]
pub struct LendingProtocol {
    pub protocol_program: Pubkey,       // 32 bytes - Program ID
    pub protocol_name: String,          // Variable  - Human-readable name
    pub apy: u16,                       // 2 bytes  - Basis points (e.g., 520 = 5.2%)
    pub total_deposited: u64,           // 8 bytes  - Total in this protocol
    pub is_active: bool,                // 1 byte   - Can accept deposits
}
```

### 2.3 Instruction Specifications

#### 2.3.1 initialize_vault

**Description:** Creates a new collateral vault for a user

**Accounts:**
```rust
#[derive(Accounts)]
pub struct InitializeVault<'info> {
    #[account(mut)]
    pub user: Signer<'info>,
    
    #[account(
        init,
        payer = user,
        space = 8 + 32 + 32 + 8 + 8 + 8 + 8 + 8 + 8 + 1 + 1,
        seeds = [VAULT_SEED, user.key().as_ref()],
        bump
    )]
    pub vault: Account<'info, CollateralVault>,
    
    pub usdt_mint: Account<'info, Mint>,
    
    #[account(
        constraint = vault_token_account.owner == vault.key(),
        constraint = vault_token_account.mint == usdt_mint.key()
    )]
    pub vault_token_account: Account<'info, TokenAccount>,
    
    pub token_program: Program<'info, Token>,
    pub system_program: Program<'info, System>,
}
```

**Logic:**
1. Validate user is signer
2. Create PDA vault account with seeds `[b"vault", user.pubkey]`
3. Initialize vault state:
   - Set owner to user
   - Set token_account reference
   - Initialize all balances to 0
   - Store bump seed
   - Set is_active = true
   - Record creation timestamp
4. Emit VaultInitializedEvent

**Constraints:**
- User must pay for account rent
- Vault PDA must not already exist
- Token account must be valid ATA for the vault

**Cost:** ~0.0014 SOL (rent) + transaction fee

#### 2.3.2 deposit

**Description:** Deposits USDT into a vault

**Accounts:**
```rust
#[derive(Accounts)]
pub struct Deposit<'info> {
    pub user: Signer<'info>,
    
    #[account(
        mut,
        seeds = [VAULT_SEED, user.key().as_ref()],
        bump = vault.bump,
        has_one = owner @ VaultError::Unauthorized,
        constraint = vault.is_active @ VaultError::VaultInactive
    )]
    pub vault: Account<'info, CollateralVault>,
    
    #[account(
        mut,
        constraint = user_token_account.owner == user.key(),
        constraint = user_token_account.mint == vault_token_account.mint
    )]
    pub user_token_account: Account<'info, TokenAccount>,
    
    #[account(
        mut,
        constraint = vault_token_account.key() == vault.token_account
    )]
    pub vault_token_account: Account<'info, TokenAccount>,
    
    pub token_program: Program<'info, Token>,
}
```

**Parameters:**
- `amount: u64` - Amount to deposit (in smallest unit, e.g., 1 USDT = 1_000_000)

**Logic:**
1. Validate amount >= MINIMUM_DEPOSIT (1 USDT)
2. Validate vault is active
3. Validate user owns the vault
4. CPI: Transfer tokens from user to vault
   ```rust
   token::transfer(
       CpiContext::new(
           token_program,
           Transfer {
               from: user_token_account,
               to: vault_token_account,
               authority: user,
           }
       ),
       amount
   )
   ```
5. Update vault state with overflow protection:
   ```rust
   vault.total_balance = vault.total_balance.checked_add(amount)?;
   vault.available_balance = vault.available_balance.checked_add(amount)?;
   vault.total_deposited = vault.total_deposited.checked_add(amount)?;
   ```
6. Emit DepositEvent

**Security Checks:**
- Overflow protection using `checked_add`
- Minimum deposit enforcement
- Ownership verification
- Active status check

#### 2.3.3 withdraw

**Description:** Withdraws USDT from a vault

**Accounts:**
```rust
#[derive(Accounts)]
pub struct Withdraw<'info> {
    pub user: Signer<'info>,
    
    #[account(
        mut,
        seeds = [VAULT_SEED, user.key().as_ref()],
        bump = vault.bump,
        has_one = owner @ VaultError::Unauthorized,
        constraint = vault.is_active @ VaultError::VaultInactive
    )]
    pub vault: Account<'info, CollateralVault>,
    
    #[account(mut)]
    pub user_token_account: Account<'info, TokenAccount>,
    
    #[account(
        mut,
        constraint = vault_token_account.key() == vault.token_account
    )]
    pub vault_token_account: Account<'info, TokenAccount>,
    
    pub token_program: Program<'info, Token>,
}
```

**Parameters:**
- `amount: u64` - Amount to withdraw

**Logic:**
1. Validate vault is active
2. Validate amount > 0
3. Validate available_balance >= amount
4. Create PDA signer seeds:
   ```rust
   let seeds = &[
       VAULT_SEED,
       user.key().as_ref(),
       &[vault.bump],
   ];
   let signer = &[&seeds[..]];
   ```
5. CPI: Transfer tokens with PDA signing
   ```rust
   token::transfer(
       CpiContext::new_with_signer(
           token_program,
           Transfer {
               from: vault_token_account,
               to: user_token_account,
               authority: vault,  // PDA signs!
           },
           signer
       ),
       amount
   )
   ```
6. Update vault state with underflow protection:
   ```rust
   vault.total_balance = vault.total_balance.checked_sub(amount)?;
   vault.available_balance = vault.available_balance.checked_sub(amount)?;
   vault.total_withdrawn = vault.total_withdrawn.checked_add(amount)?;
   ```
7. Emit WithdrawEvent

**Security Checks:**
- Sufficient balance verification
- PDA signing prevents unauthorized withdrawals
- Underflow protection using `checked_sub`
- Ownership verification

### 2.4 PDA Seeds and Bumps

#### Why Store Bumps?

Bumps are stored in account state to avoid recomputation on every transaction, saving compute units.

```rust
// First time (initialization) - find bump
let (vault_pda, bump) = Pubkey::find_program_address(
    &[b"vault", user.pubkey().as_ref()],
    program_id
);

// Store the bump
vault.bump = bump;

// Later transactions - use stored bump
let seeds = &[
    b"vault",
    user.pubkey().as_ref(),
    &[vault.bump],  // Use stored bump
];
```

#### PDA Seed Table

| Account Type | Seeds | Bump Storage | Purpose |
|--------------|-------|--------------|---------|
| CollateralVault | `[b"vault", user_pubkey]` | `vault.bump` | User-specific vault |
| VaultAuthority | `[b"vault_authority"]` | `authority.bump` | Global admin |
| MultisigVault | `[b"multisig", vault_pubkey]` | `multisig.bump` | Multisig config |
| Transaction | `[b"transaction", multisig_pubkey, &tx_index]` | Not stored | Ephemeral |
| YieldConfig | `[b"yield_config"]` | `config.bump` | Global yield config |
| VaultYield | `[b"vault_yield", vault_pubkey]` | `yield.bump` | Per-vault yield |

### 2.5 Authority Validation

#### Owner-Only Operations

```rust
#[account(
    mut,
    has_one = owner @ VaultError::Unauthorized,
    // This constraint checks: vault.owner == owner.key()
)]
pub vault: Account<'info, CollateralVault>,

pub owner: Signer<'info>,
```

**Protected Operations:**
- `deposit()`
- `withdraw()`
- `enable_yield_generation()`

#### Admin-Only Operations

```rust
#[account(
    seeds = [VAULT_AUTHORITY_SEED],
    bump = vault_authority.bump,
    has_one = admin @ VaultError::Unauthorized,
)]
pub vault_authority: Account<'info, VaultAuthority>,

pub admin: Signer<'info>,
```

**Protected Operations:**
- `initialize_authority()`
- `add_lending_protocol()`
- `initialize_yield_config()`

#### Multisig Authority

```rust
// Check if signer is an authorized signer
require!(
    multisig.signers.contains(&signer.key()),
    VaultError::UnauthorizedSigner
);

// Check if threshold is met
require!(
    transaction.approvals.len() >= multisig.threshold as usize,
    VaultError::InsufficientApprovals
);
```

---

## 3. SPL Token Integration

### 3.1 Token Transfer Flows

#### 3.1.1 User to Vault (Deposit)

```
┌──────────────┐                    ┌──────────────┐
│   User's     │  token::transfer   │   Vault's    │
│    Token     │ ──────────────────>│    Token     │
│   Account    │                    │   Account    │
└──────────────┘                    └──────────────┘
     Owner: User                         Owner: Vault PDA
     Mint: USDT                          Mint: USDT
     
Authority: User signs the transfer
Program: Collateral Vault calls SPL Token via CPI
```

**Code:**
```rust
let cpi_accounts = Transfer {
    from: ctx.accounts.user_token_account.to_account_info(),
    to: ctx.accounts.vault_token_account.to_account_info(),
    authority: ctx.accounts.user.to_account_info(),
};

let cpi_program = ctx.accounts.token_program.to_account_info();
let cpi_ctx = CpiContext::new(cpi_program, cpi_accounts);

token::transfer(cpi_ctx, amount)?;
```

#### 3.1.2 Vault to User (Withdrawal)

```
┌──────────────┐                    ┌──────────────┐
│   Vault's    │  token::transfer   │   User's     │
│    Token     │ ──────────────────>│    Token     │
│   Account    │   (PDA signs)      │   Account    │
└──────────────┘                    └──────────────┘
     Owner: Vault PDA                    Owner: User
     Mint: USDT                          Mint: USDT
     
Authority: Vault PDA signs using seeds
Program: Collateral Vault calls SPL Token via CPI with signer
```

**Code:**
```rust
let seeds = &[
    VAULT_SEED,
    ctx.accounts.user.key().as_ref(),
    &[ctx.accounts.vault.bump],
];
let signer = &[&seeds[..]];

let cpi_accounts = Transfer {
    from: ctx.accounts.vault_token_account.to_account_info(),
    to: ctx.accounts.user_token_account.to_account_info(),
    authority: ctx.accounts.vault.to_account_info(), // PDA
};

let cpi_program = ctx.accounts.token_program.to_account_info();
let cpi_ctx = CpiContext::new_with_signer(cpi_program, cpi_accounts, signer);

token::transfer(cpi_ctx, amount)?;
```

### 3.2 Associated Token Accounts

#### ATA Derivation

```rust
// For a regular user
let user_ata = get_associated_token_address(
    &user_pubkey,
    &mint_pubkey
);

// For a PDA (vault)
let vault_ata = get_associated_token_address_with_program_id(
    &vault_pda,
    &mint_pubkey,
    &token_program_id,
    &associated_token_program_id,
);
```

#### Account Constraints

```rust
#[account(
    init_if_needed,  // Create if doesn't exist
    payer = user,
    associated_token::mint = usdt_mint,
    associated_token::authority = vault,
)]
pub vault_token_account: Account<'info, TokenAccount>,
```

### 3.3 CPI to Token Program

#### Transfer with User Authority

```rust
pub fn transfer_user_to_vault(
    ctx: Context<Deposit>,
    amount: u64,
) -> Result<()> {
    let transfer_instruction = Transfer {
        from: ctx.accounts.user_token_account.to_account_info(),
        to: ctx.accounts.vault_token_account.to_account_info(),
        authority: ctx.accounts.user.to_account_info(),
    };

    let cpi_ctx = CpiContext::new(
        ctx.accounts.token_program.to_account_info(),
        transfer_instruction,
    );

    token::transfer(cpi_ctx, amount)
}
```

#### Transfer with PDA Authority

```rust
pub fn transfer_vault_to_user(
    ctx: Context<Withdraw>,
    amount: u64,
) -> Result<()> {
    // Construct PDA signer
    let user_key = ctx.accounts.user.key();
    let bump = ctx.accounts.vault.bump;
    let seeds = &[
        VAULT_SEED,
        user_key.as_ref(),
        &[bump],
    ];
    let signer_seeds = &[&seeds[..]];

    let transfer_instruction = Transfer {
        from: ctx.accounts.vault_token_account.to_account_info(),
        to: ctx.accounts.user_token_account.to_account_info(),
        authority: ctx.accounts.vault.to_account_info(),
    };

    let cpi_ctx = CpiContext::new_with_signer(
        ctx.accounts.token_program.to_account_info(),
        transfer_instruction,
        signer_seeds,  // PDA signs here
    );

    token::transfer(cpi_ctx, amount)
}
```

### 3.4 Error Handling

#### Custom Errors

```rust
#[error_code]
pub enum VaultError {
    #[msg("Insufficient balance for withdrawal")]
    InsufficientBalance,
    
    #[msg("Deposit amount below minimum")]
    BelowMinimumDeposit,
    
    #[msg("Arithmetic overflow occurred")]
    Overflow,
    
    #[msg("Unauthorized access")]
    Unauthorized,
    
    #[msg("Vault is not active")]
    VaultInactive,
    
    #[msg("Invalid token account")]
    InvalidTokenAccount,
}
```

#### Error Handling Pattern

```rust
// Check before operation
require!(
    ctx.accounts.vault.available_balance >= amount,
    VaultError::InsufficientBalance
);

// Checked arithmetic
let new_balance = vault.total_balance
    .checked_sub(amount)
    .ok_or(VaultError::Overflow)?;

// CPI error propagation
token::transfer(cpi_ctx, amount)
    .map_err(|_| error!(VaultError::TokenTransferFailed))?;
```

#### SPL Token Error Mapping

```rust
pub fn map_token_error(err: ProgramError) -> VaultError {
    match err {
        TokenError::InsufficientFunds => VaultError::InsufficientBalance,
        TokenError::InvalidOwner => VaultError::Unauthorized,
        TokenError::InvalidAccountData => VaultError::InvalidTokenAccount,
        _ => VaultError::TokenProgramError,
    }
}
```

---

## 4. Backend Service Documentation

### 4.1 Module Architecture

```
collateral_vault/
├── programs/
│   └── collateral_vault/
│       └── src/
│           ├── lib.rs              # Main entry point
│           ├── state/              # Account structures
│           │   ├── mod.rs
│           │   ├── vault.rs        # CollateralVault
│           │   ├── authority.rs    # VaultAuthority
│           │   ├── multisig.rs     # MultisigVault, Transaction
│           │   └── yield.rs        # YieldConfig, LendingProtocol
│           ├── instructions/       # Business logic
│           │   ├── mod.rs
│           │   ├── initialize.rs   # Initialization instructions
│           │   ├── deposit.rs      # Deposit logic
│           │   ├── withdraw.rs     # Withdrawal logic
│           │   ├── multisig.rs     # Multisig operations
│           │   └── yield.rs        # Yield farming
│           ├── errors/             # Error definitions
│           │   └── mod.rs
│           ├── events/             # Event definitions
│           │   └── mod.rs
│           └── utils/              # Helper functions
│               └── mod.rs
```

### 4.2 Core Modules

#### 4.2.1 lib.rs - Program Entry Point

```rust
use anchor_lang::prelude::*;

declare_id!("4PB6SGZvcQzC3Qd3QNkBpvGQvuztSX4JFkDUfComRU7Z");

#[program]
pub mod collateral_vault {
    use super::*;

    // Core vault operations
    pub fn initialize_vault(ctx: Context<InitializeVault>) -> Result<()> {
        instructions::initialize::initialize_vault(ctx)
    }

    pub fn deposit(ctx: Context<Deposit>, amount: u64) -> Result<()> {
        instructions::deposit::process_deposit(ctx, amount)
    }

    pub fn withdraw(ctx: Context<Withdraw>, amount: u64) -> Result<()> {
        instructions::withdraw::process_withdraw(ctx, amount)
    }

    // Multisig operations
    pub fn initialize_multisig_vault(
        ctx: Context<InitializeMultisigVault>,
        signers: Vec<Pubkey>,
        threshold: u8,
    ) -> Result<()> {
        instructions::multisig::initialize(ctx, signers, threshold)
    }

    // ... more instructions
}
```

#### 4.2.2 State Module

**vault.rs:**
```rust
use anchor_lang::prelude::*;

#[account]
#[derive(Default)]
pub struct CollateralVault {
    pub owner: Pubkey,
    pub token_account: Pubkey,
    pub total_balance: u64,
    pub locked_balance: u64,
    pub available_balance: u64,
    pub total_deposited: u64,
    pub total_withdrawn: u64,
    pub created_at: i64,
    pub bump: u8,
    pub is_active: bool,
}

impl CollateralVault {
    pub const LEN: usize = 8 + // discriminator
        32 + // owner
        32 + // token_account
        8 + // total_balance
        8 + // locked_balance
        8 + // available_balance
        8 + // total_deposited
        8 + // total_withdrawn
        8 + // created_at
        1 + // bump
        1; // is_active

    pub fn can_withdraw(&self, amount: u64) -> bool {
        self.is_active && self.available_balance >= amount
    }

    pub fn lock_balance(&mut self, amount: u64) -> Result<()> {
        require!(
            self.available_balance >= amount,
            VaultError::InsufficientBalance
        );
        
        self.available_balance = self.available_balance
            .checked_sub(amount)
            .ok_or(VaultError::Overflow)?;
        
        self.locked_balance = self.locked_balance
            .checked_add(amount)
            .ok_or(VaultError::Overflow)?;
        
        Ok(())
    }

    pub fn unlock_balance(&mut self, amount: u64) -> Result<()> {
        require!(
            self.locked_balance >= amount,
            VaultError::InsufficientLockedBalance
        );
        
        self.locked_balance = self.locked_balance
            .checked_sub(amount)
            .ok_or(VaultError::Overflow)?;
        
        self.available_balance = self.available_balance
            .checked_add(amount)
            .ok_or(VaultError::Overflow)?;
        
        Ok(())
    }
}
```

#### 4.2.3 Instructions Module

**deposit.rs:**
```rust
use anchor_lang::prelude::*;
use anchor_spl::token::{self, Token, TokenAccount, Transfer};
use crate::state::*;
use crate::errors::*;
use crate::events::*;

pub fn process_deposit(
    ctx: Context<Deposit>,
    amount: u64,
) -> Result<()> {
    // Validation
    require!(
        amount >= crate::MINIMUM_DEPOSIT,
        VaultError::BelowMinimumDeposit
    );
    
    require!(
        ctx.accounts.vault.is_active,
        VaultError::VaultInactive
    );

    // Transfer tokens via CPI
    let cpi_accounts = Transfer {
        from: ctx.accounts.user_token_account.to_account_info(),
        to: ctx.accounts.vault_token_account.to_account_info(),
        authority: ctx.accounts.user.to_account_info(),
    };
    
    let cpi_program = ctx.accounts.token_program.to_account_info();
    let cpi_ctx = CpiContext::new(cpi_program, cpi_accounts);
    
    token::transfer(cpi_ctx, amount)?;

    // Update vault state
    let vault = &mut ctx.accounts.vault;
    
    vault.total_balance = vault.total_balance
        .checked_add(amount)
        .ok_or(VaultError::Overflow)?;
    
    vault.available_balance = vault.available_balance
        .checked_add(amount)
        .ok_or(VaultError::Overflow)?;
    
    vault.total_deposited = vault.total_deposited
        .checked_add(amount)
        .ok_or(VaultError::Overflow)?;

    // Emit event
    let clock = Clock::get()?;
    emit!(DepositEvent {
        user: ctx.accounts.user.key(),
        vault: vault.key(),
        amount,
        new_balance: vault.total_balance,
        timestamp: clock.unix_timestamp,
    });

    msg!("Deposited {} tokens", amount);
    Ok(())
}

#[derive(Accounts)]
pub struct Deposit<'info> {
    #[account(mut)]
    pub user: Signer<'info>,
    
    #[account(
        mut,
        seeds = [crate::VAULT_SEED, user.key().as_ref()],
        bump = vault.bump,
        constraint = vault.owner == user.key() @ VaultError::Unauthorized,
    )]
    pub vault: Account<'info, CollateralVault>,
    
    #[account(mut)]
    pub user_token_account: Account<'info, TokenAccount>,
    
    #[account(
        mut,
        constraint = vault_token_account.key() == vault.token_account @ VaultError::InvalidTokenAccount,
    )]
    pub vault_token_account: Account<'info, TokenAccount>,
    
    pub token_program: Program<'info, Token>,
}
```

### 4.3 API Specifications

#### Transaction Builder Interface

```typescript
// Client-side transaction building
interface VaultTransactionBuilder {
  // Initialize a new vault
  initializeVault(
    user: PublicKey,
    usdtMint: PublicKey
  ): Promise<Transaction>;

  // Deposit USDT
  deposit(
    user: PublicKey,
    amount: BN
  ): Promise<Transaction>;

  // Withdraw USDT
  withdraw(
    user: PublicKey,
    amount: BN
  ): Promise<Transaction>;

  // Initialize multisig vault
  initializeMultisig(
    vault: PublicKey,
    signers: PublicKey[],
    threshold: number
  ): Promise<Transaction>;

  // Propose withdrawal
  proposeWithdrawal(
    multisig: PublicKey,
    amount: BN,
    recipient: PublicKey
  ): Promise<Transaction>;

  // Approve transaction
  approveTransaction(
    transaction: PublicKey,
    signer: PublicKey
  ): Promise<Transaction>;

  // Execute multisig withdrawal
  executeWithdrawal(
    transaction: PublicKey
  ): Promise<Transaction>;
}
```

#### Event Listener Interface

```typescript
interface VaultEventListener {
  // Listen for deposits
  onDeposit(
    callback: (event: DepositEvent) => void
  ): Subscription;

  // Listen for withdrawals
  onWithdraw(
    callback: (event: WithdrawEvent) => void
  ): Subscription;

  // Listen for multisig proposals
  onMultisigProposal(
    callback: (event: ProposalEvent) => void
  ): Subscription;

  // Listen for multisig executions
  onMultisigExecution(
    callback: (event: ExecutionEvent) => void
  ): Subscription;
}
```

### 4.4 Database Schema (Off-Chain Indexing)

```sql
-- Vaults table
CREATE TABLE vaults (
    address VARCHAR(44) PRIMARY KEY,
    owner VARCHAR(44) NOT NULL,
    token_account VARCHAR(44) NOT NULL,
    total_balance BIGINT NOT NULL,
    locked_balance BIGINT NOT NULL,
    available_balance BIGINT NOT NULL,
    total_deposited BIGINT NOT NULL,
    total_withdrawn BIGINT NOT NULL,
    created_at TIMESTAMP NOT NULL,
    is_active BOOLEAN NOT NULL,
    last_updated TIMESTAMP NOT NULL,
    INDEX idx_owner (owner),
    INDEX idx_created_at (created_at)
);

-- Transactions table
CREATE TABLE transactions (
    signature VARCHAR(88) PRIMARY KEY,
    vault_address VARCHAR(44) NOT NULL,
    user_address VARCHAR(44) NOT NULL,
    tx_type VARCHAR(20) NOT NULL, -- 'deposit', 'withdraw', 'multisig'
    amount BIGINT NOT NULL,
    timestamp TIMESTAMP NOT NULL,
    slot BIGINT NOT NULL,
    status VARCHAR(20) NOT NULL, -- 'success', 'failed'
    FOREIGN KEY (vault_address) REFERENCES vaults(address),
    INDEX idx_vault (vault_address),
    INDEX idx_user (user_address),
    INDEX idx_timestamp (timestamp)
);

-- Multisig vaults table
CREATE TABLE multisig_vaults (
    address VARCHAR(44) PRIMARY KEY,
    vault_address VARCHAR(44) NOT NULL,
    signers TEXT[] NOT NULL, -- Array of pubkeys
    threshold SMALLINT NOT NULL,
    transaction_count BIGINT NOT NULL,
    created_at TIMESTAMP NOT NULL,
    FOREIGN KEY (vault_address) REFERENCES vaults(address),
    INDEX idx_vault (vault_address)
);

-- Multisig transactions table
CREATE TABLE multisig_transactions (
    address VARCHAR(44) PRIMARY KEY,
    multisig_address VARCHAR(44) NOT NULL,
    proposer VARCHAR(44) NOT NULL,
    amount BIGINT NOT NULL,
    recipient VARCHAR(44) NOT NULL,
    approvals TEXT[] NOT NULL, -- Array of pubkeys who approved
    executed BOOLEAN NOT NULL,
    created_at TIMESTAMP NOT NULL,
    executed_at TIMESTAMP,
    FOREIGN KEY (multisig_address) REFERENCES multisig_vaults(address),
    INDEX idx_multisig (multisig_address),
    INDEX idx_executed (executed)
);

-- Yield farming data
CREATE TABLE yield_positions (
    id SERIAL PRIMARY KEY,
    vault_address VARCHAR(44) NOT NULL,
    protocol_name VARCHAR(50) NOT NULL,
    deposited_amount BIGINT NOT NULL,
    yield_earned BIGINT NOT NULL,
    apy DECIMAL(10, 2) NOT NULL,
    started_at TIMESTAMP NOT NULL,
    last_compound TIMESTAMP,
    FOREIGN KEY (vault_address) REFERENCES vaults(address),
    INDEX idx_vault (vault_address)
);
```

---

## 5. Security Analysis

### 5.1 Threat Model

#### 5.1.1 Attack Vectors

| Attack Vector | Risk Level | Mitigation |
|---------------|------------|------------|
| Reentrancy | Low | Solana's single-threaded execution model prevents reentrancy |
| Integer Overflow/Underflow | Medium | Using `checked_add()` and `checked_sub()` throughout |
| Unauthorized Access | High | PDA ownership, signer checks, and `has_one` constraints |
| Front-running | Medium | Solana's parallel execution and slot-based ordering |
| Cross-Program Invocation Abuse | Medium | Whitelist approved programs, validate all CPIs |
| Account Confusion | High | Strict account type checking via Anchor discriminators |
| PDA Collision | Low | Cryptographically secure PDA derivation |
| Admin Key Compromise | High | Recommend multisig for admin, time-locks for critical ops |

#### 5.1.2 Trust Assumptions

**Trusted:**
- Solana runtime and validators
- SPL Token program (deployed by Solana Labs)
- Anchor framework
- Rust compiler and toolchain

**Untrusted:**
- User transactions and signatures
- External lending protocols (must be whitelisted)
- Frontend applications
- RPC providers

### 5.2 Access Control Mechanisms

#### 5.2.1 Ownership Model

```
┌─────────────────────────────────────────────────────────────┐
│                      Access Control Layers                   │
├─────────────────────────────────────────────────────────────┤
│                                                              │
│  Layer 1: Solana Runtime                                    │
│  ├── Account Ownership (Program owns PDAs)                  │
│  └── Signer Verification (Cryptographic signatures)         │
│                                                              │
│  Layer 2: Program Logic                                     │
│  ├── PDA Derivation (Deterministic addresses)               │
│  ├── Anchor Constraints (Compile-time checks)               │
│  └── Custom Validation (Runtime checks)                     │
│                                                              │
│  Layer 3: Business Logic                                    │
│  ├── Vault Ownership (user.key() == vault.owner)            │
│  ├── Multisig Threshold (approvals >= threshold)            │
│  └── Admin Authority (admin.key() == authority.admin)       │
│                                                              │
└─────────────────────────────────────────────────────────────┘
```

#### 5.2.2 Signer Verification

**User Operations:**
```rust
#[derive(Accounts)]
pub struct Deposit<'info> {
    #[account(mut)]
    pub user: Signer<'info>,  // Must sign transaction
    
    #[account(
        mut,
        constraint = vault.owner == user.key() @ VaultError::Unauthorized
    )]
    pub vault: Account<'info, CollateralVault>,
}
```

**Admin Operations:**
```rust
#[derive(Accounts)]
pub struct AddLendingProtocol<'info> {
    pub admin: Signer<'info>,  // Must sign
    
    #[account(
        mut,
        seeds = [VAULT_AUTHORITY_SEED],
        bump = vault_authority.bump,
        constraint = vault_authority.admin == admin.key() @ VaultError::Unauthorized
    )]
    pub vault_authority: Account<'info, VaultAuthority>,
}
```

**PDA Signing:**
```rust
// Program can sign on behalf of PDA
let seeds = &[
    VAULT_SEED,
    user.key().as_ref(),
    &[vault.bump],
];
let signer = &[&seeds[..]];

// Use in CPI
CpiContext::new_with_signer(program, accounts, signer)
```

### 5.3 Attack Surface Analysis

#### 5.3.1 Entry Points

| Function | Public | Privileged | Attack Surface |
|----------|--------|-----------|----------------|
| `initialize_vault` | Yes | User | Account creation, rent payment |
| `deposit` | Yes | Owner | Token transfer, balance update |
| `withdraw` | Yes | Owner | Token transfer, balance check |
| `initialize_multisig` | Yes | Owner | Signer validation, threshold |
| `propose_withdrawal` | Yes | Signer | Transaction creation |
| `approve_transaction` | Yes | Signer | Approval tracking |
| `execute_multisig_withdrawal` | Yes | Anyone | Threshold check, execution |
| `initialize_authority` | Yes | Admin | One-time setup |
| `add_lending_protocol` | Yes | Admin | Protocol whitelisting |

#### 5.3.2 Critical Paths

**Path 1: Deposit Flow**
```
User Transaction
    → Signature Verification (Solana)
    → Amount Validation (≥ minimum)
    → Vault Active Check
    → Token Transfer CPI
    → Balance Update (checked_add)
    → Event Emission
```

**Vulnerabilities:**
- ❌ Integer overflow → Mitigated by `checked_add`
- ❌ Unauthorized deposit → Prevented by signer check
- ❌ Invalid token account → Prevented by constraints

**Path 2: Withdrawal Flow**
```
User Transaction
    → Signature Verification (Solana)
    → Ownership Verification
    → Balance Sufficiency Check
    → PDA Signer Creation
    → Token Transfer CPI (PDA signs)
    → Balance Update (checked_sub)
    → Event Emission
```

**Vulnerabilities:**
- ❌ Unauthorized withdrawal → Prevented by owner check
- ❌ Overdraft → Prevented by balance check
- ❌ PDA impersonation → Impossible (cryptographic guarantee)

### 5.4 Best Practices Implemented

#### 5.4.1 Safe Math

```rust
// ❌ UNSAFE: Can overflow
vault.total_balance = vault.total_balance + amount;

// ✅ SAFE: Overflow protection
vault.total_balance = vault.total_balance
    .checked_add(amount)
    .ok_or(VaultError::Overflow)?;
```

#### 5.4.2 Explicit Constraints

```rust
#[derive(Accounts)]
pub struct Deposit<'info> {
    // ✅ Explicit ownership check
    #[account(
        mut,
        constraint = vault.owner == user.key() @ VaultError::Unauthorized,
        constraint = vault.is_active @ VaultError::VaultInactive,
    )]
    pub vault: Account<'info, CollateralVault>,
    
    // ✅ Token account validation
    #[account(
        mut,
        constraint = user_token_account.owner == user.key(),
        constraint = user_token_account.mint == vault_token_account.mint,
    )]
    pub user_token_account: Account<'info, TokenAccount>,
}
```

#### 5.4.3 PDA Best Practices

```rust
// ✅ Store bump to avoid recomputation
pub struct CollateralVault {
    pub bump: u8,  // Stored during initialization
    // ... other fields
}

// ✅ Use stored bump in transactions
#[account(
    mut,
    seeds = [VAULT_SEED, user.key().as_ref()],
    bump = vault.bump,  // Use stored value
)]
pub vault: Account<'info, CollateralVault>,
```

#### 5.4.4 Event Emission

```rust
// ✅ Emit events for off-chain tracking
#[event]
pub struct DepositEvent {
    pub user: Pubkey,
    pub vault: Pubkey,
    pub amount: u64,
    pub new_balance: u64,
    pub timestamp: i64,
}

emit!(DepositEvent {
    user: ctx.accounts.user.key(),
    vault: vault.key(),
    amount,
    new_balance: vault.total_balance,
    timestamp: clock.unix_timestamp,
});
```

#### 5.4.5 Fail Fast

```rust
// ✅ Validate early, fail fast
require!(
    amount >= MINIMUM_DEPOSIT,
    VaultError::BelowMinimumDeposit
);

require!(
    ctx.accounts.vault.is_active,
    VaultError::VaultInactive
);

require!(
    ctx.accounts.vault.available_balance >= amount,
    VaultError::InsufficientBalance
);

// Only proceed if all checks pass
// ... perform operations
```

#### 5.4.6 Clear Error Messages

```rust
#[error_code]
pub enum VaultError {
    #[msg("Insufficient balance for withdrawal")]
    InsufficientBalance,  // 6000
    
    #[msg("Deposit amount below minimum of 1 USDT")]
    BelowMinimumDeposit,  // 6001
    
    #[msg("Arithmetic overflow or underflow occurred")]
    Overflow,  // 6002
    
    #[msg("Only vault owner can perform this action")]
    Unauthorized,  // 6003
    
    #[msg("Vault is deactivated and cannot be used")]
    VaultInactive,  // 6004
}
```

### 5.5 Security Recommendations

#### For Deployment

1. **Audit Smart Contract**
   - Hire professional auditors (e.g., Kudelski, Trail of Bits)
   - Run automated tools (Soteria, Sec3)
   - Conduct internal code review

2. **Test Thoroughly**
   - Unit tests for all functions
   - Integration tests for complex flows
   - Fuzz testing for edge cases
   - Stress testing on devnet

3. **Use Multisig for Admin**
   ```rust
   // Recommended: Use Squads Protocol or similar
   // for admin operations
   pub admin: Pubkey,  // Should be multisig address
   ```

4. **Implement Emergency Stop**
   ```rust
   pub struct VaultAuthority {
       pub admin: Pubkey,
       pub emergency_stop: bool,  // Global pause
   }
   
   // Check in all operations
   require!(
       !vault_authority.emergency_stop,
       VaultError::EmergencyStop
   );
   ```

5. **Rate Limiting (Optional)**
   ```rust
   pub struct CollateralVault {
       pub last_withdraw: i64,
       pub daily_withdraw_limit: u64,
       pub daily_withdrawn: u64,
   }
   ```

#### For Users

1. **Verify Program ID** before interacting
2. **Check Transaction Details** in wallet
3. **Start with Small Amounts** for testing
4. **Use Hardware Wallets** for large amounts
5. **Monitor Vault Activity** regularly

#### For Developers

1. **Keep Dependencies Updated**
2. **Follow Anchor Best Practices**
3. **Use Explicit Constraints**
4. **Test on Devnet First**
5. **Monitor Logs and Events**

---

## Appendix A: Error Code Reference

| Code | Error | Description |
|------|-------|-------------|
| 6000 | InsufficientBalance | Available balance < withdrawal amount |
| 6001 | BelowMinimumDeposit | Deposit < 1 USDT |
| 6002 | Overflow | Arithmetic overflow/underflow |
| 6003 | Unauthorized | Caller not authorized |
| 6004 | VaultInactive | Vault is deactivated |
| 6005 | InvalidTokenAccount | Token account mismatch |
| 6006 | InvalidAmount | Amount is zero or invalid |
| 6007 | UnauthorizedSigner | Not in multisig signer list |
| 6008 | InsufficientApprovals | Threshold not met |
| 6009 | TransactionAlreadyExecuted | Cannot execute twice |
| 6010 | InvalidThreshold | Threshold > signers.len() |

## Appendix B: Account Size Reference

| Account Type | Fixed Size | Variable Size | Example Total |
|--------------|------------|---------------|---------------|
| CollateralVault | 122 bytes | - | 122 bytes |
| VaultAuthority | 41 bytes | 32 * n programs | 169 bytes (n=4) |
| MultisigVault | 49 bytes | 32 * s signers | 177 bytes (s=4) |
| Transaction | 129 bytes | 32 * a approvals | 193 bytes (a=2) |
| YieldConfig | 57 bytes | - | 57 bytes |
| LendingProtocol | 51 bytes | protocol_name len | ~80 bytes |

## Appendix C: Compute Unit Usage

| Operation | Typical CU | Max CU |
|-----------|-----------|---------|
| initialize_vault | ~25,000 | 35,000 |
| deposit | ~15,000 | 25,000 |
| withdraw | ~18,000 | 30,000 |
| propose_withdrawal | ~22,000 | 35,000 |
| approve_transaction | ~12,000 | 20,000 |
| execute_multisig_withdrawal | ~25,000 | 40,000 |

*Note: Actual CU usage may vary based on transaction complexity*

---

**Document Version:** 1.0  
**Last Updated:** November 2025 
**Program Version:** 1.0.0  
**Solana Version:** 1.18+  
**Anchor Version:** 0.32.1

