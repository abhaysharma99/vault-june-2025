use anchor_lang::prelude::*;
use anchor_spl::token::{self, Token, TokenAccount, Transfer, Mint};

pub mod state;
pub mod errors;
pub mod multisig;
pub mod yield_farming;

pub use state::*;
pub use errors::*;
pub use multisig::*;
pub use yield_farming::*;

declare_id!("4PB6SGZvcQzC3Qd3QNkBpvGQvuztSX4JFkDUfComRU7Z");

pub const VAULT_SEED: &[u8] = b"vault";
pub const VAULT_AUTHORITY_SEED: &[u8] = b"vault_authority";
pub const VAULT_TOKEN_SEED: &[u8] = b"vault_token";
pub const MINIMUM_DEPOSIT: u64 = 1_000_000; // 1 USDT (6 decimals)

#[program]
pub mod collateral_vault {
    use super::*;

    /// Initialize a new user vault
    pub fn initialize_vault(ctx: Context<InitializeVault>) -> Result<()> {
        let vault: &mut Account<'_, CollateralVault> = &mut ctx.accounts.vault;
        let clock = Clock::get()?;
        
        vault.owner = ctx.accounts.user.key();
        vault.token_account = ctx.accounts.vault_token_account.key();
        vault.total_balance = 0;
        vault.locked_balance = 0;
        vault.available_balance = 0;
        vault.total_deposited = 0;
        vault.total_withdrawn = 0;
        vault.created_at = clock.unix_timestamp;
        vault.bump = ctx.bumps.vault;
        vault.is_active = true;
        
        msg!("Vault initialized for user: {}", ctx.accounts.user.key());
        
        emit!(VaultInitializedEvent {
            user: ctx.accounts.user.key(),
            vault: vault.key(),
            timestamp: clock.unix_timestamp,
        });
        
        Ok(())
    }

    /// Initialize vault authority (one-time setup)
    pub fn initialize_authority(
        ctx: Context<InitializeAuthority>, 
        authorized_programs: Vec<Pubkey>
    ) -> Result<()> {
        let authority = &mut ctx.accounts.vault_authority;
        authority.admin = ctx.accounts.admin.key();
        authority.authorized_programs = authorized_programs;
        authority.bump = ctx.bumps.vault_authority;
        
        msg!("Vault authority initialized");
        
        Ok(())
    }

    // ============ Multisig Functions ============
    
    /// Initialize a multi-signature vault
    pub fn initialize_multisig_vault(
        ctx: Context<InitializeMultisigVault>,
        signers: Vec<Pubkey>,
        threshold: u8,
    ) -> Result<()> {
        multisig::initialize_multisig_vault(ctx, signers, threshold)
    }

    /// Propose a withdrawal from multi-sig vault
    pub fn propose_withdrawal(
        ctx: Context<ProposeTransaction>,
        amount: u64,
        recipient: Pubkey,
    ) -> Result<()> {
        multisig::propose_withdrawal(ctx, amount, recipient)
    }

    /// Approve a pending transaction
    pub fn approve_transaction(ctx: Context<ApproveTransaction>) -> Result<()> {
        multisig::approve_transaction(ctx)
    }

    /// Execute an approved multisig withdrawal
    pub fn execute_multisig_withdrawal(
        ctx: Context<ExecuteMultisigWithdrawal>
    ) -> Result<()> {
        multisig::execute_multisig_withdrawal(ctx)
    }

    // ============ Yield Farming Functions ============
    
    /// Initialize yield configuration (admin only)
    pub fn initialize_yield_config(
        ctx: Context<InitializeYieldConfig>,
        min_deposit_for_yield: u64,
    ) -> Result<()> {
        yield_farming::initialize_yield_config(ctx, min_deposit_for_yield)
    }

    /// Add a lending protocol to the whitelist
    pub fn add_lending_protocol(
        ctx: Context<AddLendingProtocol>,
        protocol_program: Pubkey,
        protocol_name: String,
        apy: u16,
    ) -> Result<()> {
        yield_farming::add_lending_protocol(ctx, protocol_program, protocol_name, apy)
    }

    /// Enable yield generation for a vault
    pub fn enable_yield_generation(
        ctx: Context<EnableYieldGeneration>,
    ) -> Result<()> {
        yield_farming::enable_yield_generation(ctx)
    }

    /// Deposit idle collateral to lending protocol
    pub fn deposit_to_lending(
        ctx: Context<DepositToLending>,
        amount: u64,
    ) -> Result<()> {
        yield_farming::deposit_to_lending(ctx, amount)
    }

    /// Calculate and compound yield
    pub fn compound_yield(ctx: Context<CompoundYield>) -> Result<()> {
        yield_farming::compound_yield(ctx)
    }

    /// Withdraw from lending protocol
    pub fn withdraw_from_lending(
        ctx: Context<WithdrawFromLending>,
        amount: u64,
    ) -> Result<()> {
        yield_farming::withdraw_from_lending(ctx, amount)
    }

    /// Deposit collateral into vault
    pub fn deposit(ctx: Context<Deposit>, amount: u64) -> Result<()> {
        require!(amount >= MINIMUM_DEPOSIT, VaultError::BelowMinimumDeposit);
        require!(ctx.accounts.vault.is_active, VaultError::VaultInactive);
        
        // Transfer USDT from user to vault using CPI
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
        
        // Check for overflow
        vault.total_balance = vault.total_balance
            .checked_add(amount)
            .ok_or(VaultError::Overflow)?;
        vault.available_balance = vault.available_balance
            .checked_add(amount)
            .ok_or(VaultError::Overflow)?;
        vault.total_deposited = vault.total_deposited
            .checked_add(amount)
            .ok_or(VaultError::Overflow)?;
        
        let clock = Clock::get()?;
        
        msg!("Deposited {} to vault", amount);
        
        emit!(DepositEvent {
            user: ctx.accounts.user.key(),
            amount,
            new_balance: vault.total_balance,
            timestamp: clock.unix_timestamp,
        });
        
        Ok(())
    }

    /// Withdraw collateral from vault
    pub fn withdraw(ctx: Context<Withdraw>, amount: u64) -> Result<()> {
        require!(ctx.accounts.vault.is_active, VaultError::VaultInactive);
        require!(amount > 0, VaultError::InvalidAmount);
        require!(ctx.accounts.vault.available_balance >= amount, VaultError::InsufficientBalance);
        
        // Get bump before borrowing vault mutably
        let vault_bump = ctx.accounts.vault.bump;
        let user_key = ctx.accounts.user.key();
        
        // Create vault authority seeds for PDA signing
        let vault_seeds = &[
            VAULT_SEED,
            user_key.as_ref(),
            &[vault_bump],
        ];
        let signer_seeds = &[&vault_seeds[..]];
        
        // Transfer USDT from vault to user using CPI with PDA signer
        let cpi_accounts = Transfer {
            from: ctx.accounts.vault_token_account.to_account_info(),
            to: ctx.accounts.user_token_account.to_account_info(),
            authority: ctx.accounts.vault.to_account_info(),
        };
        
        let cpi_program = ctx.accounts.token_program.to_account_info();
        let cpi_ctx = CpiContext::new_with_signer(cpi_program, cpi_accounts, signer_seeds);
        
        token::transfer(cpi_ctx, amount)?;
        
        // Update vault state
        let vault = &mut ctx.accounts.vault;
        vault.total_balance = vault.total_balance
            .checked_sub(amount)
            .ok_or(VaultError::Underflow)?;
        vault.available_balance = vault.available_balance
            .checked_sub(amount)
            .ok_or(VaultError::Underflow)?;
        vault.total_withdrawn = vault.total_withdrawn
            .checked_add(amount)
            .ok_or(VaultError::Overflow)?;
        
        let clock = Clock::get()?;
        
        msg!("Withdrawn {} from vault", amount);
        
        emit!(WithdrawEvent {
            user: ctx.accounts.user.key(),
            amount,
            new_balance: vault.total_balance,
            timestamp: clock.unix_timestamp,
        });
        
        Ok(())
    }

    /// Lock collateral (called by authorized programs via CPI)
    pub fn lock_collateral(ctx: Context<LockCollateral>, amount: u64) -> Result<()> {
        let vault = &mut ctx.accounts.vault;
        let authority = &ctx.accounts.vault_authority;
        
        // Verify caller is authorized
        require!(
            authority.authorized_programs.contains(&ctx.accounts.caller_program.key()),
            VaultError::UnauthorizedProgram
        );
        
        require!(vault.is_active, VaultError::VaultInactive);
        require!(vault.available_balance >= amount, VaultError::InsufficientAvailableBalance);
        
        // Update balances
        vault.locked_balance = vault.locked_balance
            .checked_add(amount)
            .ok_or(VaultError::Overflow)?;
        vault.available_balance = vault.available_balance
            .checked_sub(amount)
            .ok_or(VaultError::Underflow)?;
        
        let clock = Clock::get()?;
        
        msg!("Locked {} collateral", amount);
        
        emit!(LockEvent {
            vault: vault.key(),
            amount,
            locked_balance: vault.locked_balance,
            available_balance: vault.available_balance,
            timestamp: clock.unix_timestamp,
        });
        
        Ok(())
    }

    /// Unlock collateral (called by authorized programs via CPI)
    pub fn unlock_collateral(ctx: Context<UnlockCollateral>, amount: u64) -> Result<()> {
        let vault = &mut ctx.accounts.vault;
        let authority = &ctx.accounts.vault_authority;
        
        // Verify caller is authorized
        require!(
            authority.authorized_programs.contains(&ctx.accounts.caller_program.key()),
            VaultError::UnauthorizedProgram
        );
        
        require!(vault.locked_balance >= amount, VaultError::InsufficientLockedBalance);
        
        // Update balances
        vault.locked_balance = vault.locked_balance
            .checked_sub(amount)
            .ok_or(VaultError::Underflow)?;
        vault.available_balance = vault.available_balance
            .checked_add(amount)
            .ok_or(VaultError::Overflow)?;
        
        let clock = Clock::get()?;
        
        msg!("Unlocked {} collateral", amount);
        
        emit!(UnlockEvent {
            vault: vault.key(),
            amount,
            locked_balance: vault.locked_balance,
            available_balance: vault.available_balance,
            timestamp: clock.unix_timestamp,
        });
        
        Ok(())
    }

    /// Transfer collateral between vaults (for settlements/liquidations)
    pub fn transfer_collateral(
        ctx: Context<TransferCollateral>, 
        amount: u64
    ) -> Result<()> {
        let authority = &ctx.accounts.vault_authority;
        
        // Verify caller is authorized
        require!(
            authority.authorized_programs.contains(&ctx.accounts.caller_program.key()),
            VaultError::UnauthorizedProgram
        );
        
        let from_vault = &mut ctx.accounts.from_vault;
        let to_vault = &mut ctx.accounts.to_vault;
        
        require!(from_vault.is_active, VaultError::VaultInactive);
        require!(to_vault.is_active, VaultError::VaultInactive);
        require!(from_vault.available_balance >= amount, VaultError::InsufficientBalance);
        
        // Create from vault authority seeds for PDA signing
        let from_vault_seeds = &[
            VAULT_SEED,
            from_vault.owner.as_ref(),
            &[from_vault.bump],
        ];
        let signer_seeds = &[&from_vault_seeds[..]];
        
        // Transfer tokens from vault to vault
        let cpi_accounts = Transfer {
            from: ctx.accounts.from_vault_token_account.to_account_info(),
            to: ctx.accounts.to_vault_token_account.to_account_info(),
            authority: from_vault.to_account_info(),
        };
        
        let cpi_program = ctx.accounts.token_program.to_account_info();
        let cpi_ctx = CpiContext::new_with_signer(cpi_program, cpi_accounts, signer_seeds);
        
        token::transfer(cpi_ctx, amount)?;
        
        // Update vault states
        from_vault.total_balance = from_vault.total_balance
            .checked_sub(amount)
            .ok_or(VaultError::Underflow)?;
        from_vault.available_balance = from_vault.available_balance
            .checked_sub(amount)
            .ok_or(VaultError::Underflow)?;
        
        to_vault.total_balance = to_vault.total_balance
            .checked_add(amount)
            .ok_or(VaultError::Overflow)?;
        to_vault.available_balance = to_vault.available_balance
            .checked_add(amount)
            .ok_or(VaultError::Overflow)?;
        
        let clock = Clock::get()?;
        
        msg!("Transferred {} between vaults", amount);
        
        emit!(TransferEvent {
            from_vault: from_vault.key(),
            to_vault: to_vault.key(),
            amount,
            timestamp: clock.unix_timestamp,
        });
        
        Ok(())
    }

    /// Emergency pause vault (admin only)
    pub fn pause_vault(ctx: Context<PauseVault>) -> Result<()> {
        let vault = &mut ctx.accounts.vault;
        vault.is_active = false;
        
        msg!("Vault paused");
        
        Ok(())
    }

    /// Unpause vault (admin only)
    pub fn unpause_vault(ctx: Context<UnpauseVault>) -> Result<()> {
        let vault = &mut ctx.accounts.vault;
        vault.is_active = true;
        
        msg!("Vault unpaused");
        
        Ok(())
    }

}

// Context Structures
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
    
    /// CHECK: This is the USDT mint
    pub usdt_mint: Account<'info, Mint>,
    
    
    #[account(
        constraint = vault_token_account.owner == vault.key(),
        constraint = vault_token_account.mint == usdt_mint.key()
    )]
    pub vault_token_account: Account<'info, TokenAccount>,
    
    pub token_program: Program<'info, Token>,
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct InitializeAuthority<'info> {
    #[account(mut)]
    pub admin: Signer<'info>,
    
    #[account(
        init,
        payer = admin,
        space = 8 + 32 + 4 + (32 * 10) + 1, // Support up to 10 authorized programs
        seeds = [VAULT_AUTHORITY_SEED],
        bump
    )]
    pub vault_authority: Account<'info, VaultAuthority>,
    
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct Deposit<'info> {
    #[account(mut)]
    pub user: Signer<'info>,
    
    #[account(
        mut,
        seeds = [VAULT_SEED, user.key().as_ref()],
        bump = vault.bump,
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

#[derive(Accounts)]
pub struct Withdraw<'info> {
    #[account(mut)]
    pub user: Signer<'info>,
    
    #[account(
        mut,
        seeds = [VAULT_SEED, user.key().as_ref()],
        bump = vault.bump,
        constraint = vault.owner == user.key()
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

#[derive(Accounts)]
pub struct LockCollateral<'info> {
    /// CHECK: The calling program that wants to lock collateral
    pub caller_program: Signer<'info>,
    
    #[account(
        mut,
        seeds = [VAULT_SEED, vault_owner.key().as_ref()],
        bump = vault.bump,
    )]
    pub vault: Account<'info, CollateralVault>,
    
    /// CHECK: Owner of the vault
    pub vault_owner: AccountInfo<'info>,
    
    #[account(
        seeds = [VAULT_AUTHORITY_SEED],
        bump = vault_authority.bump,
    )]
    pub vault_authority: Account<'info, VaultAuthority>,
}

#[derive(Accounts)]
pub struct UnlockCollateral<'info> {
    /// CHECK: The calling program that wants to unlock collateral
    pub caller_program: Signer<'info>,
    
    #[account(
        mut,
        seeds = [VAULT_SEED, vault_owner.key().as_ref()],
        bump = vault.bump,
    )]
    pub vault: Account<'info, CollateralVault>,
    
    /// CHECK: Owner of the vault
    pub vault_owner: AccountInfo<'info>,
    
    #[account(
        seeds = [VAULT_AUTHORITY_SEED],
        bump = vault_authority.bump,
    )]
    pub vault_authority: Account<'info, VaultAuthority>,
}

#[derive(Accounts)]
pub struct TransferCollateral<'info> {
    /// CHECK: The calling program that wants to transfer collateral
    pub caller_program: Signer<'info>,
    
    #[account(
        mut,
        seeds = [VAULT_SEED, from_vault.owner.as_ref()],
        bump = from_vault.bump,
    )]
    pub from_vault: Account<'info, CollateralVault>,
    
    #[account(
        mut,
        seeds = [VAULT_SEED, to_vault.owner.as_ref()],
        bump = to_vault.bump,
    )]
    pub to_vault: Account<'info, CollateralVault>,
    
    #[account(
        mut,
        constraint = from_vault_token_account.key() == from_vault.token_account
    )]
    pub from_vault_token_account: Account<'info, TokenAccount>,
    
    #[account(
        mut,
        constraint = to_vault_token_account.key() == to_vault.token_account
    )]
    pub to_vault_token_account: Account<'info, TokenAccount>,
    
    #[account(
        seeds = [VAULT_AUTHORITY_SEED],
        bump = vault_authority.bump,
    )]
    pub vault_authority: Account<'info, VaultAuthority>,
    
    pub token_program: Program<'info, Token>,
}

#[derive(Accounts)]
pub struct PauseVault<'info> {
    #[account(mut)]
    pub admin: Signer<'info>,
    
    #[account(
        mut,
        seeds = [VAULT_SEED, vault_owner.key().as_ref()],
        bump = vault.bump,
    )]
    pub vault: Account<'info, CollateralVault>,
    
    /// CHECK: Owner of the vaul
    pub vault_owner: AccountInfo<'info>,
    
    #[account(
        seeds = [VAULT_AUTHORITY_SEED],
        bump = vault_authority.bump,
        constraint = vault_authority.admin == admin.key()
    )]
    pub vault_authority: Account<'info, VaultAuthority>,
}

#[derive(Accounts)]
pub struct UnpauseVault<'info> {
    #[account(mut)]
    pub admin: Signer<'info>,
    
    #[account(
        mut,
        seeds = [VAULT_SEED, vault_owner.key().as_ref()],
        bump = vault.bump,
    )]
    pub vault: Account<'info, CollateralVault>,
    
    /// CHECK: Owner of the vault
    pub vault_owner: AccountInfo<'info>,
    
    #[account(
        seeds = [VAULT_AUTHORITY_SEED],
        bump = vault_authority.bump,
        constraint = vault_authority.admin == admin.key()
    )]
    pub vault_authority: Account<'info, VaultAuthority>,
}

// Events
#[event]
pub struct VaultInitializedEvent {
    pub user: Pubkey,
    pub vault: Pubkey,
    pub timestamp: i64,
}

#[event]
pub struct DepositEvent {
    pub user: Pubkey,
    pub amount: u64,
    pub new_balance: u64,
    pub timestamp: i64,
}

#[event]
pub struct WithdrawEvent {
    pub user: Pubkey,
    pub amount: u64,
    pub new_balance: u64,
    pub timestamp: i64,
}

#[event]
pub struct LockEvent {
    pub vault: Pubkey,
    pub amount: u64,
    pub locked_balance: u64,
    pub available_balance: u64,
    pub timestamp: i64,
}

#[event]
pub struct UnlockEvent {
    pub vault: Pubkey,
    pub amount: u64,
    pub locked_balance: u64,
    pub available_balance: u64,
    pub timestamp: i64,
}

#[event]
pub struct TransferEvent {
    pub from_vault: Pubkey,
    pub to_vault: Pubkey,
    pub amount: u64,
    pub timestamp: i64,
}