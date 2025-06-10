#!/bin/bash

echo "Setting up Solana development environment..."

# Check if Solana is installed
if ! command -v solana &> /dev/null; then
    echo "Solana CLI not found. Please install it first:"
    echo "sh -c \"\$(curl -sSfL https://release.solana.com/stable/install)\""
    exit 1
fi

# Check if Anchor is installed
if ! command -v anchor &> /dev/null; then
    echo "Anchor not found. Please install it first:"
    echo "cargo install --git https://github.com/coral-xyz/anchor anchor-cli --locked"
    exit 1
fi

# Install Solana BPF tools
echo "Installing Solana BPF tools..."
cargo install --git https://github.com/solana-labs/cargo-build-sbf.git cargo-build-sbf --locked

# Set Solana to localhost for testing
solana config set --url localhost

# Generate a new keypair if needed
if [ ! -f ~/.config/solana/id.json ]; then
    echo "Generating new Solana keypair..."
    solana-keygen new --no-passphrase
fi

echo "Setup complete! You can now run:"
echo "  anchor build    - to build the program"
echo "  anchor test     - to run tests"
echo "  anchor deploy   - to deploy to localnet"
