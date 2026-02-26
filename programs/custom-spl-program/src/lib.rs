use anchor_lang::prelude::*;

declare_id!("6xheW1ME3vDg7yAjfjuTn4HwfaoSxnqzzXyvwXY8C1Sk");

#[program]
pub mod custom_spl_program {
    use super::*;

    pub fn create_token_mint(
        ctx: Context<CreateTokenMint>,
        decimals: u8,
        freeze_authority: Option<Pubkey>,
    ) -> Result<()> {
        let token_mint = &mut ctx.accounts.token_mint;
        token_mint.mint_authority = ctx.accounts.owner.key();
        token_mint.supply = 0;
        token_mint.decimals = decimals;
        token_mint.freeze_authority = freeze_authority;
        Ok(())
    }

    pub fn create_token_account(
        ctx: Context<CreateTokenAccount>,
        delegate: Option<Pubkey>,
        delegated_amount: Option<u64>,
        close_authority: Option<Pubkey>,
    ) -> Result<()> {
        let token_account = &mut ctx.accounts.token_account;
        token_account.token_mint = ctx.accounts.token_mint.key();
        token_account.owner = ctx.accounts.owner.key();
        token_account.amount = 0;
        token_account.delegate = delegate;
        token_account.delegated_amount = delegated_amount.unwrap_or(0);
        token_account.close_authority = close_authority;
        token_account.bump = ctx.bumps.token_account;
        token_account.state = AccountState::Initialized;
        Ok(())
    }

    pub fn mint_token(ctx: Context<MintToken>, amount: u64) -> Result<()> {
        let mint_owner = &mut ctx.accounts.mint_owner;
        let token_mint = &mut ctx.accounts.token_mint;
        let token_account = &mut ctx.accounts.token_account;
        let token_account_owner = &mut ctx.accounts.token_account_owner;

        require!(
            token_mint.mint_authority == mint_owner.key(),
            MyError::UnauthorizedTokenMintOwner
        );

        if token_account.owner == Pubkey::default() {
            create_account(
                token_account,
                token_account_owner,
                token_mint,
                ctx.bumps.token_account,
            );
        }

        token_mint.supply += amount;
        token_account.amount += amount;
        Ok(())
    }

    pub fn transfer_token(ctx: Context<TransferToken>, amount: u64) -> Result<()> {
        let to_token_account = &mut ctx.accounts.to_token_account;
        let to = &mut ctx.accounts.to;
        let from_token_account = &mut ctx.accounts.from_token_account;
        let token_mint = &mut ctx.accounts.token_mint;

        require!(
            from_token_account.state != AccountState::Frozen,
            MyError::FrozenAccount
        );
        require!(
            from_token_account.amount >= amount,
            MyError::InsufficientBalance
        );

        if to_token_account.owner == Pubkey::default() {
            create_account(to_token_account, to, token_mint, ctx.bumps.to_token_account);
        }

        from_token_account.amount -= amount;
        to_token_account.amount += amount;

        Ok(())
    }

    pub fn transfer_delegated_token(
        ctx: Context<TransferDelegatedToken>,
        amount: u64,
    ) -> Result<()> {
        let delegated_owner = &mut ctx.accounts.delegated_owner;
        let to_token_account = &mut ctx.accounts.to_token_account;
        let to = &mut ctx.accounts.to;
        let from_token_account = &mut ctx.accounts.from_token_account;
        let token_mint = &mut ctx.accounts.token_mint;

        require!(
            from_token_account.state != AccountState::Frozen,
            MyError::FrozenAccount
        );
        require!(
            from_token_account.delegate.is_some(),
            MyError::NotADelegatedAccount
        );
        require!(
            from_token_account.delegate.unwrap() == delegated_owner.key(),
            MyError::InvaidDelegatedOwner
        );
        require!(
            from_token_account.amount >= amount,
            MyError::InsufficientBalance
        );
        require!(
            from_token_account.delegated_amount >= amount,
            MyError::InsufficientDelegateBalance
        );

        if to_token_account.owner == Pubkey::default() {
            create_account(to_token_account, to, token_mint, ctx.bumps.to_token_account)
        }

        from_token_account.amount -= amount;
        to_token_account.amount += amount;
        from_token_account.delegated_amount -= amount;

        Ok(())
    }

    pub fn freeze_account(ctx: Context<FreezeAccount>) -> Result<()> {
        let mint_owner = &mut ctx.accounts.mint_owner;
        let token_mint = &mut ctx.accounts.token_mint;
        let token_account = &mut ctx.accounts.token_account;

        require!(
            token_mint.mint_authority == mint_owner.key(),
            MyError::UnauthorizedTokenMintOwner
        );

        token_account.state = AccountState::Frozen;
        Ok(())
    }
}

pub fn create_account(
    token_account: &mut Account<'_, TokenAccount>,
    owner: &mut SystemAccount<'_>,
    token_mint: &mut Account<'_, TokenMint>,
    bump: u8,
) {
    token_account.owner = owner.key();
    token_account.amount = 0;
    token_account.token_mint = token_mint.key();
    token_account.delegated_amount = 0;
    token_account.bump = bump;
}

#[account]
#[derive(InitSpace)]
pub struct TokenMint {
    pub mint_authority: Pubkey,
    pub supply: u64,
    pub decimals: u8,
    pub freeze_authority: Option<Pubkey>,
}

#[account]
#[derive(InitSpace)]
pub struct TokenAccount {
    pub token_mint: Pubkey,
    pub owner: Pubkey,
    pub amount: u64,
    pub state: AccountState,
    pub delegate: Option<Pubkey>,
    pub delegated_amount: u64,
    pub close_authority: Option<Pubkey>,
    pub bump: u8,
}

#[derive(Accounts)]
pub struct CreateTokenMint<'info> {
    #[account(mut)]
    pub owner: Signer<'info>,

    #[account(init, payer = owner, space = TokenMint::INIT_SPACE)]
    pub token_mint: Account<'info, TokenMint>,

    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct CreateTokenAccount<'info> {
    #[account(mut)]
    pub owner: Signer<'info>,

    #[account(init, payer = owner, space = TokenAccount::INIT_SPACE, seeds = [owner.key().as_ref(), token_mint.key().as_ref()], bump)]
    pub token_account: Account<'info, TokenAccount>,

    #[account(mut)]
    pub token_mint: Account<'info, TokenMint>,

    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct MintToken<'info> {
    #[account(mut)]
    pub mint_owner: Signer<'info>, // Authority

    #[account(mut)]
    pub token_mint: Account<'info, TokenMint>, // Mint

    pub token_account_owner: SystemAccount<'info>, // To

    #[account(init_if_needed, payer = mint_owner, space = TokenAccount::INIT_SPACE, seeds = [token_account_owner.key().as_ref(), token_mint.key().as_ref()], bump)]
    pub token_account: Account<'info, TokenAccount>,

    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct TransferToken<'info> {
    #[account(mut)]
    pub from: Signer<'info>,

    #[account(mut)]
    pub token_mint: Account<'info, TokenMint>,

    pub to: SystemAccount<'info>,

    #[account(mut, seeds = [from.key().as_ref(), token_mint.key().as_ref()], bump = from_token_account.bump)]
    pub from_token_account: Account<'info, TokenAccount>,

    #[account(init_if_needed, payer = from, space = TokenAccount::INIT_SPACE, seeds = [to.key().as_ref(), token_mint.key().as_ref()], bump)]
    pub to_token_account: Account<'info, TokenAccount>,

    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct TransferDelegatedToken<'info> {
    #[account(mut)]
    pub delegated_owner: Signer<'info>,

    #[account(mut)]
    pub token_mint: Account<'info, TokenMint>,

    pub from: SystemAccount<'info>,
    pub to: SystemAccount<'info>,

    #[account(mut, seeds = [from.key().as_ref(), token_mint.key().as_ref()], bump = from_token_account.bump)]
    pub from_token_account: Account<'info, TokenAccount>,

    #[account(init_if_needed, payer = delegated_owner, space = TokenAccount::INIT_SPACE, seeds = [to.key().as_ref(), token_mint.key().as_ref()], bump)]
    pub to_token_account: Account<'info, TokenAccount>,

    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct FreezeAccount<'info> {
    #[account(mut)]
    pub mint_owner: Signer<'info>,

    #[account(mut)]
    pub token_mint: Account<'info, TokenMint>,

    pub token_account_owner: SystemAccount<'info>,

    #[account(mut, seeds = [token_account_owner.key().as_ref(), token_mint.key().as_ref()], bump = token_account.bump)]
    pub token_account: Account<'info, TokenAccount>,
}

#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, Debug, Eq, PartialEq, InitSpace)]
pub enum AccountState {
    Initialized,
    Frozen,
}

#[error_code]
pub enum MyError {
    #[msg("The account is not initialized")]
    AccountNotInitialized,
    #[msg("You are not authorized to modify this account")]
    Unauthorized,
    #[msg("You do not own this token mint")]
    UnauthorizedTokenMintOwner,
    #[msg("Insufficient balance")]
    InsufficientBalance,
    #[msg("Account is frozen")]
    FrozenAccount,
    #[msg("Delegated account for this account does not exist")]
    NotADelegatedAccount,
    #[msg("Invaid delegated owner")]
    InvaidDelegatedOwner,
    #[msg("Insufficient delegate balance")]
    InsufficientDelegateBalance,
}
