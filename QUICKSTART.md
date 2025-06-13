# 🚀 Quick Start Guide

## Deploy & Test in 5 Minutes

### Step 1: Setup (1 min)
\`\`\`bash
cd collateral_vault
yarn install
solana config set --url https://api.devnet.solana.com
solana-keygen new  # If you don't have a wallet
solana airdrop 2
\`\`\`

### Step 2: Build & Deploy (2 min)
\`\`\`bash
anchor build
anchor deploy
\`\`\`

### Step 3: Test (2 min)
\`\`\`bash
anchor test
\`\`\`

## Expected Output
\`\`\`
  18 passing (9s)
\`\`\`

## Next Steps
- Read DEPLOYMENT_GUIDE.md for full deployment
- Run scripts/interact-multisig.ts for multisig demo
- Run scripts/interact-yield.ts for yield farming demo

## Need Help?
- Check FEATURES_SUMMARY.md for feature docs
- Review tests/ for examples
- See scripts/ for interaction examples

**You're ready to go! 🎉**

