use anchor_lang::prelude::*;
use crate::state::*;
use crate::errors::VaultError;

pub const YIELD_CONFIG_SEED: &[u8] = b"yield_config";
pub const YIELD_VAULT_SEED: &[u8] = b"yield_vault";

/// Yield configuration for the protocol
#[account]
pub struct YieldConfig {
    pub admin: Pubkey,
    pub lending_protocols: Vec<LendingProtocol>,
    pub active_protocol: Option<Pubkey>,
    pub total_deposited: u64,
    pub total_yield_earned: u64,
    pub auto_compound: bool,
    pub min_deposit_for_yield: u64,
    pub bump: u8,
}

/// Supported lending protocols
#[derive(AnchorSerialize, AnchorDeserialize, Clone)]
pub struct LendingProtocol {
    pub protocol_program: Pubkey,
    pub protocol_name: String,
    pub apy: u16, // Basis points (100 = 1%)
    pub is_active: bool,
}

/// User's yield tracking
#[account]
pub struct YieldVault {
    pub owner: Pubkey,
    pub vault: Pubkey,
    pub deposited_amount: u64,
    pub yield_earned: u64,
    pub last_compound_timestamp: i64,
    pub auto_compound_enabled: bool,
    pub bump: u8,
}

/// Initialize yield configuration (admin only)
pub fn initialize_yield_config(
    ctx: Context<InitializeYieldConfig>,
    min_deposit_for_yield: u64,
) -> Result<()> {
    let config = &mut ctx.accounts.yield_config;
    
    config.admin = ctx.accounts.admin.key();
    config.lending_protocols = Vec::new();
    config.active_protocol = None;
    config.total_deposited = 0;
    config.total_yield_earned = 0;
    config.auto_compound = true;
    config.min_deposit_for_yield = min_deposit_for_yield;
    config.bump = ctx.bumps.yield_config;
    
    msg!("Yield configuration initialized");
    
    Ok(())
}

/// Add a lending protocol to the whitelist
pub fn add_lending_protocol(
    ctx: Context<AddLendingProtocol>,
    protocol_program: Pubkey,
    protocol_name: String,
    apy: u16,
) -> Result<()> {
    let config = &mut ctx.accounts.yield_config;
    
    require!(ctx.accounts.admin.key() == config.admin, VaultError::UnauthorizedAdmin);
    require!(protocol_name.len() <= 32, VaultError::NameTooLong);
    require!(apy <= 10000, VaultError::InvalidAPY); // Max 100% APY
    
    // Check if protocol already exists
    for protocol in &config.lending_protocols {
        if protocol.protocol_program == protocol_program {
            return err!(VaultError::ProtocolAlreadyExists);
        }
    }
    
    let name_for_log = protocol_name.clone();
    
    config.lending_protocols.push(LendingProtocol {
        protocol_program,
        protocol_name,
        apy,
        is_active: true,
    });
    
    msg!("Added lending protocol: {} with {}% APY", name_for_log, apy as f64 / 100.0);
    
    Ok(())
}

/// Enable yield generation for a vault
pub fn enable_yield_generation(
    ctx: Context<EnableYieldGeneration>,
) -> Result<()> {
    let vault = &ctx.accounts.vault;
    let yield_vault = &mut ctx.accounts.yield_vault;
    let config = &ctx.accounts.yield_config;
    
    require!(vault.owner == ctx.accounts.user.key(), VaultError::UnauthorizedUser);
    require!(vault.available_balance >= config.min_deposit_for_yield, VaultError::BelowMinimumForYield);
    
    yield_vault.owner = ctx.accounts.user.key();
    yield_vault.vault = vault.key();
    yield_vault.deposited_amount = 0;
    yield_vault.yield_earned = 0;
    yield_vault.last_compound_timestamp = Clock::get()?.unix_timestamp;
    yield_vault.auto_compound_enabled = true;
    yield_vault.bump = ctx.bumps.yield_vault;
    
    msg!("Yield generation enabled for vault {}", vault.key());
    
    Ok(())
}

/// Deposit idle collateral to lending protocol
pub fn deposit_to_lending(
    ctx: Context<DepositToLending>,
    amount: u64,
) -> Result<()> {
    let vault = &mut ctx.accounts.vault;
    let yield_vault = &mut ctx.accounts.yield_vault;
    let config = &ctx.accounts.yield_config;
    
    require!(config.active_protocol.is_some(), VaultError::NoActiveProtocol);
    require!(vault.available_balance >= amount, VaultError::InsufficientBalance);
    
    // In a real implementation, this would CPI to the lending protocol
    // For now, we'll simulate the deposit
    vault.available_balance = vault.available_balance
        .checked_sub(amount)
        .ok_or(VaultError::Underflow)?;
    
    yield_vault.deposited_amount = yield_vault.deposited_amount
        .checked_add(amount)
        .ok_or(VaultError::Overflow)?;
    
    // Update global stats
    let config = &mut ctx.accounts.yield_config;
    config.total_deposited = config.total_deposited
        .checked_add(amount)
        .ok_or(VaultError::Overflow)?;
    
    msg!("Deposited {} to lending protocol", amount);
    
    Ok(())
}

/// Calculate and compound yield
pub fn compound_yield(
    ctx: Context<CompoundYield>,
) -> Result<()> {
    let yield_vault = &mut ctx.accounts.yield_vault;
    let config = &ctx.accounts.yield_config;
    let clock = Clock::get()?;
    
    require!(yield_vault.deposited_amount > 0, VaultError::NoDepositsToCompound);
    
    // Calculate time elapsed since last compound
    let time_elapsed = clock.unix_timestamp
        .checked_sub(yield_vault.last_compound_timestamp)
        .ok_or(VaultError::Underflow)?;
    
    // Calculate yield (simplified - in reality would query lending protocol)
    let active_protocol = config.lending_protocols
        .iter()
        .find(|p| Some(p.protocol_program) == config.active_protocol)
        .ok_or(VaultError::NoActiveProtocol)?;
    
    // Calculate yield: principal * APY * time_elapsed / (365 * 24 * 3600 * 10000)
    let yield_amount = (yield_vault.deposited_amount as u128)
        .checked_mul(active_protocol.apy as u128)
        .ok_or(VaultError::Overflow)?
        .checked_mul(time_elapsed as u128)
        .ok_or(VaultError::Overflow)?
        .checked_div(365 * 24 * 3600 * 10000)
        .ok_or(VaultError::Overflow)? as u64;
    
    if yield_vault.auto_compound_enabled {
        // Add yield to deposited amount (compound)
        yield_vault.deposited_amount = yield_vault.deposited_amount
            .checked_add(yield_amount)
            .ok_or(VaultError::Overflow)?;
    }
    
    yield_vault.yield_earned = yield_vault.yield_earned
        .checked_add(yield_amount)
        .ok_or(VaultError::Overflow)?;
    
    yield_vault.last_compound_timestamp = clock.unix_timestamp;
    
    // Update global stats
    let config = &mut ctx.accounts.yield_config;
    config.total_yield_earned = config.total_yield_earned
        .checked_add(yield_amount)
        .ok_or(VaultError::Overflow)?;
    
    msg!("Compounded yield: {} tokens", yield_amount);
    
    Ok(())
}

/// Withdraw from lending protocol
pub fn withdraw_from_lending(
    ctx: Context<WithdrawFromLending>,
    amount: u64,
) -> Result<()> {
    let vault = &mut ctx.accounts.vault;
    let yield_vault = &mut ctx.accounts.yield_vault;
    
    require!(yield_vault.deposited_amount >= amount, VaultError::InsufficientYieldDeposit);
    
    // In a real implementation, this would CPI to the lending protocol
    // For now, we'll simulate the withdrawal
    yield_vault.deposited_amount = yield_vault.deposited_amount
        .checked_sub(amount)
        .ok_or(VaultError::Underflow)?;
    
    vault.available_balance = vault.available_balance
        .checked_add(amount)
        .ok_or(VaultError::Overflow)?;
    
    // Update global stats
    let config = &mut ctx.accounts.yield_config;
    config.total_deposited = config.total_deposited
        .checked_sub(amount)
        .ok_or(VaultError::Underflow)?;
    
    msg!("Withdrawn {} from lending protocol", amount);
    
    Ok(())
}

// Context structs for yield operations
#[derive(Accounts)]
pub struct InitializeYieldConfig<'info> {
    #[account(mut)]
    pub admin: Signer<'info>,
    
    #[account(
        init,
        payer = admin,
        space = 8 + 32 + 4 + (100 * 10) + 33 + 8 + 8 + 1 + 8 + 1, // Support up to 10 protocols
        seeds = [YIELD_CONFIG_SEED],
        bump
    )]
    pub yield_config: Account<'info, YieldConfig>,
    
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct AddLendingProtocol<'info> {
    pub admin: Signer<'info>,
    
    #[account(mut)]
    pub yield_config: Account<'info, YieldConfig>,
}

#[derive(Accounts)]
pub struct EnableYieldGeneration<'info> {
    #[account(mut)]
    pub user: Signer<'info>,
    
    pub vault: Account<'info, CollateralVault>,
    
    #[account(
        init,
        payer = user,
        space = 8 + 32 + 32 + 8 + 8 + 8 + 1 + 1,
        seeds = [YIELD_VAULT_SEED, vault.key().as_ref()],
        bump
    )]
    pub yield_vault: Account<'info, YieldVault>,
    
    pub yield_config: Account<'info, YieldConfig>,
    
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct DepositToLending<'info> {
    pub user: Signer<'info>,
    
    #[account(
        mut,
        constraint = vault.owner == user.key()
    )]
    pub vault: Account<'info, CollateralVault>,
    
    #[account(
        mut,
        seeds = [YIELD_VAULT_SEED, vault.key().as_ref()],
        bump = yield_vault.bump,
    )]
    pub yield_vault: Account<'info, YieldVault>,
    
    #[account(mut)]
    pub yield_config: Account<'info, YieldConfig>,
}

#[derive(Accounts)]
pub struct CompoundYield<'info> {
    pub user: Signer<'info>,
    
    #[account(
        mut,
        seeds = [YIELD_VAULT_SEED, yield_vault.vault.as_ref()],
        bump = yield_vault.bump,
    )]
    pub yield_vault: Account<'info, YieldVault>,
    
    #[account(mut)]
    pub yield_config: Account<'info, YieldConfig>,
}

#[derive(Accounts)]
pub struct WithdrawFromLending<'info> {
    pub user: Signer<'info>,
    
    #[account(
        mut,
        constraint = vault.owner == user.key()
    )]
    pub vault: Account<'info, CollateralVault>,
    
    #[account(
        mut,
        seeds = [YIELD_VAULT_SEED, vault.key().as_ref()],
        bump = yield_vault.bump,
    )]
    pub yield_vault: Account<'info, YieldVault>,
    
    #[account(mut)]
    pub yield_config: Account<'info, YieldConfig>,
}
