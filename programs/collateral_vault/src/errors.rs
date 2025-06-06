use anchor_lang::prelude::*;

// Error codes
#[error_code]
pub enum VaultError {
    #[msg("Deposit amount is below minimum requirement")]
    BelowMinimumDeposit,
    #[msg("Invalid amount")]
    InvalidAmount,
    #[msg("Insufficient balance")]
    InsufficientBalance,
    #[msg("Insufficient available balance")]
    InsufficientAvailableBalance,
    #[msg("Insufficient locked balance")]
    InsufficientLockedBalance,
    #[msg("Vault is inactive")]
    VaultInactive,
    #[msg("Unauthorized program")]
    UnauthorizedProgram,
    #[msg("Arithmetic overflow")]
    Overflow,
    #[msg("Arithmetic underflow")]
    Underflow,
    
    // Multi-sig errors
    #[msg("Insufficient signers for multi-sig")]
    InsufficientSigners,
    #[msg("Invalid threshold value")]
    InvalidThreshold,
    #[msg("Initializer must be in signers list")]
    InitializerNotInSigners,
    #[msg("Not a signer of the multi-sig")]
    NotASigner,
    #[msg("Pending transaction already exists")]
    PendingTransactionExists,
    #[msg("Transaction has expired")]
    TransactionExpired,
    #[msg("Already signed this transaction")]
    AlreadySigned,
    #[msg("No pending transaction")]
    NoPendingTransaction,
    #[msg("Insufficient signatures for execution")]
    InsufficientSignatures,
    #[msg("Invalid transaction type")]
    InvalidTransactionType,
    
    // Yield errors
    #[msg("Unauthorized admin")]
    UnauthorizedAdmin,
    #[msg("Protocol name too long")]
    NameTooLong,
    #[msg("Invalid APY value")]
    InvalidAPY,
    #[msg("Protocol already exists")]
    ProtocolAlreadyExists,
    #[msg("Unauthorized user")]
    UnauthorizedUser,
    #[msg("Balance below minimum for yield")]
    BelowMinimumForYield,
    #[msg("No active lending protocol")]
    NoActiveProtocol,
    #[msg("No deposits to compound")]
    NoDepositsToCompound,
    #[msg("Insufficient yield deposit")]
    InsufficientYieldDeposit,
}
