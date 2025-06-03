# System Architecture - Solana Collateral Vault

## Architecture Diagrams

### High-Level System Overview

```
┌────────────────────────────────────────────────────────────────────────┐
│                           CLIENT LAYER                                  │
│  ┌──────────────┐  ┌──────────────┐  ┌──────────────┐                 │
│  │  Web3 dApp   │  │   CLI Tool   │  │  Mobile App  │                 │
│  └──────────────┘  └──────────────┘  └──────────────┘                 │
│         │                 │                  │                          │
│         └─────────────────┴──────────────────┘                          │
│                           │                                             │
│                    JSON-RPC API                                         │
└────────────────────────────────────────────────────────────────────────┘
                             │
                             ↓
┌────────────────────────────────────────────────────────────────────────┐
│                        RPC NODE LAYER                                   │
│  ┌──────────────────────────────────────────────────────────────────┐  │
│  │  Solana RPC Nodes (Mainnet/Devnet/Localnet)                     │  │
│  │  • Transaction Validation                                        │  │
│  │  • Account Query                                                 │  │
│  │  • Event Subscription                                            │  │
│  └──────────────────────────────────────────────────────────────────┘  │
└────────────────────────────────────────────────────────────────────────┘
                             │
                             ↓
┌────────────────────────────────────────────────────────────────────────┐
│                      SOLANA BLOCKCHAIN LAYER                            │
│  ┌──────────────────────────────────────────────────────────────────┐  │
│  │                  Runtime & Virtual Machine                       │  │
│  │  ┌─────────────────────────────────────────────────────────┐    │  │
│  │  │        Collateral Vault Program (BPF Bytecode)          │    │  │
│  │  │                                                           │    │  │
│  │  │  ┌──────────────┐  ┌──────────────┐  ┌──────────────┐  │    │  │
│  │  │  │Core Module   │  │Multisig      │  │Yield Farming │  │    │  │
│  │  │  │• initialize  │  │• propose     │  │• enable      │  │    │  │
│  │  │  │• deposit     │  │• approve     │  │• deposit     │  │    │  │
│  │  │  │• withdraw    │  │• execute     │  │• compound    │  │    │  │
│  │  │  └──────────────┘  └──────────────┘  └──────────────┘  │    │  │
│  │  └─────────────────────────────────────────────────────────┘    │  │
│  │                           │  CPI  │                              │  │
│  │  ┌────────────────────────┴───────┴────────────────────────┐    │  │
│  │  │              System Programs                             │    │  │
│  │  │  • SPL Token Program                                     │    │  │
│  │  │  • System Program                                        │    │  │
│  │  │  • Associated Token Program                              │    │  │
│  │  └──────────────────────────────────────────────────────────┘    │  │
│  └──────────────────────────────────────────────────────────────────┘  │
│                                                                         │
│  ┌──────────────────────────────────────────────────────────────────┐  │
│  │                    On-Chain Account Storage                      │  │
│  │  • Vault PDAs           • Token Accounts                         │  │
│  │  • Multisig Config      • Yield Config                           │  │
│  │  • Transaction Records  • Authority Accounts                     │  │
│  └──────────────────────────────────────────────────────────────────┘  │
└────────────────────────────────────────────────────────────────────────┘
                             │
                             ↓
┌────────────────────────────────────────────────────────────────────────┐
│                      OFF-CHAIN INDEXER (Optional)                       │
│  ┌──────────────────────────────────────────────────────────────────┐  │
│  │  Event Listener → Database → API Server → Analytics Dashboard   │  │
│  └──────────────────────────────────────────────────────────────────┘  │
└────────────────────────────────────────────────────────────────────────┘
```

### Program Module Architecture

```
┌──────────────────────────────────────────────────────────────┐
│                   Collateral Vault Program                    │
├──────────────────────────────────────────────────────────────┤
│                                                               │
│  ┌────────────────────────────────────────────────────────┐  │
│  │                    Entry Point (lib.rs)                │  │
│  │  • Program ID Declaration                              │  │
│  │  • Instruction Dispatch                                │  │
│  │  • Global Constants                                    │  │
│  └────────────────────────────────────────────────────────┘  │
│                          │                                    │
│       ┌──────────────────┼──────────────────┐                │
│       │                  │                  │                │
│  ┌────▼────┐      ┌──────▼──────┐   ┌──────▼──────┐         │
│  │  State  │      │Instructions │   │   Errors    │         │
│  │ Module  │      │   Module    │   │   Module    │         │
│  │         │      │             │   │             │         │
│  │• Vault  │      │• initialize │   │• Custom     │         │
│  │• Auth   │      │• deposit    │   │  Errors     │         │
│  │• Multisig│     │• withdraw   │   │• Error      │         │
│  │• Yield  │      │• multisig   │   │  Codes      │         │
│  └────┬────┘      │• yield      │   └─────────────┘         │
│       │           └──────┬──────┘                            │
│       │                  │                                   │
│       │           ┌──────▼──────┐                            │
│       │           │   Events    │                            │
│       │           │   Module    │                            │
│       │           │             │                            │
│       │           │• Deposit    │                            │
│       │           │• Withdraw   │                            │
│       │           │• Multisig   │                            │
│       │           └─────────────┘                            │
│       │                                                      │
│  ┌────▼────────┐                                             │
│  │   Utils     │                                             │
│  │   Module    │                                             │
│  │             │                                             │
│  │• Helpers    │                                             │
│  │• Validators │                                             │
│  └─────────────┘                                             │
│                                                               │
└──────────────────────────────────────────────────────────────┘
```

### Data Flow - Deposit Operation

```
┌─────────┐
│  User   │
└────┬────┘
     │ 1. Sign & Send Transaction
     │    {instruction: deposit, amount: 100 USDT}
     ↓
┌────────────────┐
│   RPC Node     │
└────┬───────────┘
     │ 2. Validate & Forward
     ↓
┌─────────────────────────────────────────────────────┐
│            Collateral Vault Program                 │
│  ┌──────────────────────────────────────────────┐   │
│  │ 3. Instruction Handler (deposit)             │   │
│  │    ↓                                         │   │
│  │ 4. Validate Accounts                         │   │
│  │    • Check vault.owner == user               │   │
│  │    • Check vault.is_active                   │   │
│  │    • Check amount >= MINIMUM                 │   │
│  │    ↓                                         │   │
│  │ 5. CPI to SPL Token Program ────────────────┼───┼→ [SPL Token]
│  │    transfer(                                 │   │   Transfer
│  │      from: user_token_account,               │   │   100 USDT
│  │      to: vault_token_account,                │   │
│  │      authority: user,                        │   │   [Success]
│  │      amount: 100_000_000                     │   │       │
│  │    )                                         │   │  ←────┘
│  │    ↓                                         │   │
│  │ 6. Update Vault State                        │   │
│  │    vault.total_balance += 100 USDT           │   │
│  │    vault.available_balance += 100 USDT       │   │
│  │    vault.total_deposited += 100 USDT         │   │
│  │    ↓                                         │   │
│  │ 7. Emit Event                                │   │
│  │    DepositEvent {                            │   │
│  │      user, vault, amount, new_balance        │   │
│  │    }                                         │   │
│  └──────────────────────────────────────────────┘   │
└─────────────────────────────────────────────────────┘
     │ 8. Return Success
     ↓
┌────────────────┐
│   RPC Node     │
└────┬───────────┘
     │ 9. Transaction Confirmation
     ↓
┌─────────┐
│  User   │ ✅ Deposit Complete
└─────────┘
```

### Data Flow - Withdrawal Operation

```
┌─────────┐
│  User   │
└────┬────┘
     │ 1. Sign & Send Transaction
     │    {instruction: withdraw, amount: 50 USDT}
     ↓
┌────────────────┐
│   RPC Node     │
└────┬───────────┘
     │ 2. Validate & Forward
     ↓
┌─────────────────────────────────────────────────────┐
│            Collateral Vault Program                 │
│  ┌──────────────────────────────────────────────┐   │
│  │ 3. Instruction Handler (withdraw)            │   │
│  │    ↓                                         │   │
│  │ 4. Validate Accounts & Balance               │   │
│  │    • Check vault.owner == user               │   │
│  │    • Check vault.available_balance >= 50     │   │
│  │    • Check amount > 0                        │   │
│  │    ↓                                         │   │
│  │ 5. Create PDA Signer                         │   │
│  │    seeds = [b"vault", user_key, bump]        │   │
│  │    ↓                                         │   │
│  │ 6. CPI to SPL Token Program ────────────────┼───┼→ [SPL Token]
│  │    transfer_with_signer(                     │   │   Transfer
│  │      from: vault_token_account,              │   │   50 USDT
│  │      to: user_token_account,                 │   │   (PDA signs)
│  │      authority: vault_pda [signer],          │   │
│  │      amount: 50_000_000                      │   │   [Success]
│  │    )                                         │   │       │
│  │    ↓                                         │   │  ←────┘
│  │ 7. Update Vault State                        │   │
│  │    vault.total_balance -= 50 USDT            │   │
│  │    vault.available_balance -= 50 USDT        │   │
│  │    vault.total_withdrawn += 50 USDT          │   │
│  │    ↓                                         │   │
│  │ 8. Emit Event                                │   │
│  │    WithdrawEvent {                           │   │
│  │      user, vault, amount, new_balance        │   │
│  │    }                                         │   │
│  └──────────────────────────────────────────────┘   │
└─────────────────────────────────────────────────────┘
     │ 9. Return Success
     ↓
┌────────────────┐
│   RPC Node     │
└────┬───────────┘
     │ 10. Transaction Confirmation
     ↓
┌─────────┐
│  User   │ ✅ Withdrawal Complete
└─────────┘
```

### Account Relationship Diagram

```
┌─────────────────────────────────────────────────────────────────┐
│                         User Wallet                              │
│                      (Regular Account)                           │
│                   Keypair: user.keypair                          │
└───────────────────┬─────────────────────────────────────────────┘
                    │ owns
                    ↓
┌─────────────────────────────────────────────────────────────────┐
│                    User's Token Account                          │
│                   (Associated Token Account)                     │
│  Derived: get_associated_token_address(user, usdt_mint)         │
│  Owner: User Wallet                                             │
│  Mint: USDT                                                     │
│  Balance: User's USDT balance                                   │
└─────────────────────────────────────────────────────────────────┘
                    │
                    │ deposits/withdraws
                    ↓
┌─────────────────────────────────────────────────────────────────┐
│                    Collateral Vault (PDA)                        │
│  Derived: find_program_address([b"vault", user_key], program)   │
│  Owner: Collateral Vault Program                                │
│  ┌───────────────────────────────────────────────────────────┐  │
│  │ State:                                                     │  │
│  │  owner: User Wallet PublicKey                             │  │
│  │  token_account: Vault Token Account PublicKey             │  │
│  │  total_balance: 100 USDT                                  │  │
│  │  available_balance: 80 USDT                               │  │
│  │  locked_balance: 20 USDT                                  │  │
│  │  total_deposited: 150 USDT                                │  │
│  │  total_withdrawn: 50 USDT                                 │  │
│  │  created_at: 1699999999                                   │  │
│  │  bump: 255                                                │  │
│  │  is_active: true                                          │  │
│  └───────────────────────────────────────────────────────────┘  │
└───────────────────┬─────────────────────────────────────────────┘
                    │ references
                    ↓
┌─────────────────────────────────────────────────────────────────┐
│                  Vault's Token Account                           │
│                (Associated Token Account)                        │
│  Derived: get_associated_token_address(vault_pda, usdt_mint)    │
│  Owner: Vault PDA                                               │
│  Mint: USDT                                                     │
│  Balance: Actual 100 USDT tokens                                │
└─────────────────────────────────────────────────────────────────┘
```

### Multisig Flow Diagram

```
Signer 1           Signer 2           Signer 3          Contract
   │                  │                  │                 │
   │ 1. proposeWithdrawal(amount, recipient)              │
   │──────────────────────────────────────────────────────>│
   │                  │                  │                 │
   │                  │                  │  2. Create Transaction
   │                  │                  │     index: 0
   │                  │                  │     proposer: Signer1
   │                  │                  │     approvals: [Signer1]
   │                  │                  │     executed: false
   │<─────────────────────────────────────────────────────┤
   │                  │                  │                 │
   │                  │ 3. approveTransaction(tx_index=0)  │
   │                  │────────────────────────────────────>│
   │                  │                  │                 │
   │                  │                  │  4. Add approval
   │                  │                  │     approvals: [Signer1, Signer2]
   │                  │                  │     Check: 2 >= threshold (2)
   │                  │<─────────────────────────────────┤ ✅ Threshold met!
   │                  │                  │                 │
   │ 5. executeMultisigWithdrawal(tx_index=0)             │
   │──────────────────────────────────────────────────────>│
   │                  │                  │                 │
   │                  │                  │  6. Validate
   │                  │                  │     • Check threshold met
   │                  │                  │     • Check not executed
   │                  │                  │     • Transfer tokens
   │                  │                  │     • Mark executed
   │<─────────────────────────────────────────────────────┤
   │                  │                  │                 │
   │ ✅ Withdrawal Complete              │                 │
   │                  │                  │                 │
```

### Yield Farming Integration

```
┌─────────────────────────────────────────────────────────────────┐
│                      Collateral Vault                            │
│  ┌───────────────────────────────────────────────────────────┐  │
│  │  Available Balance: 100 USDT                             │  │
│  │  Locked in Lending: 0 USDT                               │  │
│  └───────────────────────────────────────────────────────────┘  │
└───────────────────┬─────────────────────────────────────────────┘
                    │
                    │ 1. User enables yield generation
                    ↓
┌─────────────────────────────────────────────────────────────────┐
│                   Yield Farming Module                           │
│  ┌───────────────────────────────────────────────────────────┐  │
│  │ 2. Check min_deposit_for_yield                           │  │
│  │ 3. Select whitelisted lending protocol                   │  │
│  └───────────────────────────────────────────────────────────┘  │
└───────────────────┬─────────────────────────────────────────────┘
                    │ 4. depositToLending(50 USDT)
                    ↓
┌─────────────────────────────────────────────────────────────────┐
│                  Lending Protocol (e.g., Solend)                 │
│  ┌───────────────────────────────────────────────────────────┐  │
│  │ 5. Receive 50 USDT                                        │  │
│  │ 6. Issue cTokens (collateral tokens)                      │  │
│  │ 7. Start accruing interest at APY%                        │  │
│  └───────────────────────────────────────────────────────────┘  │
└───────────────────┬─────────────────────────────────────────────┘
                    │
                    │ Time passes... interest accrues
                    │
                    │ 8. compoundYield()
                    ↓
┌─────────────────────────────────────────────────────────────────┐
│                   Yield Farming Module                           │
│  ┌───────────────────────────────────────────────────────────┐  │
│  │ 9. Claim earned interest (e.g., 2.5 USDT)                │  │
│  │ 10. Re-deposit into lending protocol                      │  │
│  │ 11. Update vault.total_balance += 2.5 USDT               │  │
│  └───────────────────────────────────────────────────────────┘  │
└─────────────────────────────────────────────────────────────────┘
                    │
                    ↓
┌─────────────────────────────────────────────────────────────────┐
│                      Collateral Vault                            │
│  ┌───────────────────────────────────────────────────────────┐  │
│  │  Available Balance: 50 USDT                              │  │
│  │  Locked in Lending: 52.5 USDT (50 + 2.5 yield)           │  │
│  │  Total Balance: 102.5 USDT                               │  │
│  └───────────────────────────────────────────────────────────┘  │
└─────────────────────────────────────────────────────────────────┘
```

### Deployment Architecture

```
┌─────────────────────────────────────────────────────────────────┐
│                       Development Phase                          │
│  ┌───────────────────────────────────────────────────────────┐  │
│  │  Local Development                                        │  │
│  │  • Solana Test Validator (localhost:8899)                 │  │
│  │  • Anchor CLI for building                                │  │
│  │  • TypeScript tests                                       │  │
│  └───────────────────────────────────────────────────────────┘  │
└─────────────────────────────────────────────────────────────────┘
                             │
                             │ anchor build
                             │ anchor test
                             ↓
┌─────────────────────────────────────────────────────────────────┐
│                         Testing Phase                            │
│  ┌───────────────────────────────────────────────────────────┐  │
│  │  Devnet Deployment                                        │  │
│  │  • Public Solana Devnet                                   │  │
│  │  • Airdrop SOL for testing                                │  │
│  │  • Integration tests                                      │  │
│  │  • UI/UX testing                                          │  │
│  └───────────────────────────────────────────────────────────┘  │
└─────────────────────────────────────────────────────────────────┘
                             │
                             │ Security audit
                             │ Final review
                             ↓
┌─────────────────────────────────────────────────────────────────┐
│                       Production Phase                           │
│  ┌───────────────────────────────────────────────────────────┐  │
│  │  Mainnet-Beta Deployment                                  │  │
│  │  • Solana Mainnet-Beta                                    │  │
│  │  • Immutable program                                      │  │
│  │  • Real funds                                             │  │
│  │  • Monitoring & alerts                                    │  │
│  └───────────────────────────────────────────────────────────┘  │
└─────────────────────────────────────────────────────────────────┘
```

---

## Component Specifications

### Core Components

#### 1. Vault Management
- **Purpose:** Handle user vault creation and state management
- **Key Functions:** `initialize_vault`, state updates
- **Storage:** CollateralVault account (122 bytes)
- **Dependencies:** System Program, Token Program

#### 2. Token Operations
- **Purpose:** Manage USDT deposits and withdrawals
- **Key Functions:** `deposit`, `withdraw`
- **CPI Targets:** SPL Token Program
- **Security:** PDA signing, balance checks

#### 3. Multi-Signature
- **Purpose:** Enable shared vault control
- **Key Functions:** `initialize_multisig`, `propose_withdrawal`, `approve_transaction`, `execute`
- **Storage:** MultisigVault, Transaction accounts
- **Features:** Threshold-based approval, signer validation

#### 4. Yield Farming
- **Purpose:** Generate passive income on idle collateral
- **Key Functions:** `enable_yield`, `deposit_to_lending`, `compound_yield`
- **Integration:** External lending protocols (whitelisted)
- **Admin:** Protocol whitelisting, APY tracking

### External Integrations

#### SPL Token Program
- **Address:** `TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA`
- **Purpose:** Token transfers and account management
- **Usage:** All deposit/withdrawal operations

#### System Program
- **Address:** `11111111111111111111111111111111`
- **Purpose:** Account creation and rent payments
- **Usage:** Vault initialization

#### Associated Token Program
- **Address:** `ATokenGPvbdGVxr1b2hvZbsiqW5xWH25efTNsLJA8knL`
- **Purpose:** Deterministic token account addresses
- **Usage:** Token account derivation

---

**Document Version:** 1.0  
**Last Updated:** November 2024

