use anchor_lang::prelude::*;
use crate::state::*;
use crate::errors::VaultError;

pub const MULTISIG_SEED: &[u8] = b"multisig";

/// Multi-signature vault configuration
#[account]
pub struct MultisigVault {
    pub vault: Pubkey,
    pub signers: Vec<Pubkey>,
    pub threshold: u8,
    pub pending_transaction: Option<PendingTransaction>,
    pub bump: u8,
}

/// Pending transaction for multi-sig approval
#[derive(AnchorSerialize, AnchorDeserialize, Clone)]
pub struct PendingTransaction {
    pub transaction_type: TransactionType,
    pub amount: u64,
    pub recipient: Option<Pubkey>,
    pub signatures: Vec<Pubkey>,
    pub created_at: i64,
    pub expires_at: i64,
}

#[derive(AnchorSerialize, AnchorDeserialize, Clone, PartialEq)]
pub enum TransactionType {
    Withdrawal,
    Transfer,
    AddSigner,
    RemoveSigner,
    ChangeThreshold,
}

/// Initialize a multi-signature vault
pub fn initialize_multisig_vault(
    ctx: Context<InitializeMultisigVault>,
    signers: Vec<Pubkey>,
    threshold: u8,
) -> Result<()> {
    require!(signers.len() >= 2, VaultError::InsufficientSigners);
    require!(threshold > 0 && threshold <= signers.len() as u8, VaultError::InvalidThreshold);
    require!(signers.contains(&ctx.accounts.initializer.key()), VaultError::InitializerNotInSigners);
    
    let multisig = &mut ctx.accounts.multisig_vault;
    multisig.vault = ctx.accounts.vault.key();
    multisig.signers = signers;
    multisig.threshold = threshold;
    multisig.pending_transaction = None;
    multisig.bump = ctx.bumps.multisig_vault;
    
    msg!("Multisig vault initialized with {} signers and threshold {}", 
         multisig.signers.len(), threshold);
    
    Ok(())
}

/// Propose a withdrawal from multi-sig vault
pub fn propose_withdrawal(
    ctx: Context<ProposeTransaction>,
    amount: u64,
    recipient: Pubkey,
) -> Result<()> {
    let multisig = &mut ctx.accounts.multisig_vault;
    let clock = Clock::get()?;
    
    require!(multisig.signers.contains(&ctx.accounts.proposer.key()), VaultError::NotASigner);
    require!(multisig.pending_transaction.is_none(), VaultError::PendingTransactionExists);
    
    multisig.pending_transaction = Some(PendingTransaction {
        transaction_type: TransactionType::Withdrawal,
        amount,
        recipient: Some(recipient),
        signatures: vec![ctx.accounts.proposer.key()],
        created_at: clock.unix_timestamp,
        expires_at: clock.unix_timestamp + 86400, // 24 hours
    });
    
    msg!("Withdrawal proposed: {} to {}", amount, recipient);
    
    Ok(())
}

/// Approve a pending transaction
pub fn approve_transaction(ctx: Context<ApproveTransaction>) -> Result<()> {
    let multisig = &mut ctx.accounts.multisig_vault;
    let clock = Clock::get()?;
    
    require!(multisig.signers.contains(&ctx.accounts.signer.key()), VaultError::NotASigner);
    
    if let Some(ref mut pending) = multisig.pending_transaction {
        require!(clock.unix_timestamp < pending.expires_at, VaultError::TransactionExpired);
        require!(!pending.signatures.contains(&ctx.accounts.signer.key()), VaultError::AlreadySigned);
        
        pending.signatures.push(ctx.accounts.signer.key());
        
        msg!("Transaction approved by {}. Total signatures: {}/{}", 
             ctx.accounts.signer.key(), pending.signatures.len(), multisig.threshold);
    } else {
        return err!(VaultError::NoPendingTransaction);
    }
    
    Ok(())
}

/// Execute an approved transaction
pub fn execute_multisig_withdrawal(ctx: Context<ExecuteMultisigWithdrawal>) -> Result<()> {
    let multisig = &mut ctx.accounts.multisig_vault;
    let vault = &mut ctx.accounts.vault;
    
    if let Some(ref pending) = multisig.pending_transaction {
        require!(
            pending.signatures.len() >= multisig.threshold as usize,
            VaultError::InsufficientSignatures
        );
        require!(
            pending.transaction_type == TransactionType::Withdrawal,
            VaultError::InvalidTransactionType
        );
        
        let amount = pending.amount;
        let recipient = pending.recipient.unwrap();
        
        // Perform the withdrawal using existing vault logic
        require!(vault.available_balance >= amount, VaultError::InsufficientBalance);
        
        // Clear pending transaction
        multisig.pending_transaction = None;
        
        msg!("Multisig withdrawal executed: {} to {}", amount, recipient);
        
        // The actual token transfer would be handled by calling the main vault's withdraw function
    } else {
        return err!(VaultError::NoPendingTransaction);
    }
    
    Ok(())
}

// Context structs for multi-sig operations
#[derive(Accounts)]
pub struct InitializeMultisigVault<'info> {
    #[account(mut)]
    pub initializer: Signer<'info>,
    
    pub vault: Account<'info, CollateralVault>,
    
    #[account(
        init,
        payer = initializer,
        space = 8 + 32 + 4 + (32 * 10) + 1 + 1 + 200, // Support up to 10 signers
        seeds = [MULTISIG_SEED, vault.key().as_ref()],
        bump
    )]
    pub multisig_vault: Account<'info, MultisigVault>,
    
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct ProposeTransaction<'info> {
    pub proposer: Signer<'info>,
    
    #[account(mut)]
    pub multisig_vault: Account<'info, MultisigVault>,
}

#[derive(Accounts)]
pub struct ApproveTransaction<'info> {
    pub signer: Signer<'info>,
    
    #[account(mut)]
    pub multisig_vault: Account<'info, MultisigVault>,
}

#[derive(Accounts)]
pub struct ExecuteMultisigWithdrawal<'info> {
    pub executor: Signer<'info>,
    
    #[account(mut)]
    pub multisig_vault: Account<'info, MultisigVault>,
    
    #[account(mut)]
    pub vault: Account<'info, CollateralVault>,
}

