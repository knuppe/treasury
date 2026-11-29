-- Crypto operations and the crypto type used in the tax report.

-- What a trade row is. `trade` is a market purchase or sale (every row before this migration).
-- `swap` is one crypto exchanged directly for another: a sell leg and a buy leg at the same
-- market value, with no cash. `transfer` moves the position between two accounts (an exchange
-- and a wallet): a sell leg and a buy leg that carry the cost and realize no result.
-- `staking`, `airdrop`, `mining` and `reward` are quantities received without a purchase: a buy
-- leg at the market value of the day, paired with an income event of the same value.
ALTER TABLE trade ADD COLUMN kind TEXT NOT NULL DEFAULT 'trade'
    CHECK (kind IN ('trade', 'swap', 'transfer', 'staking', 'airdrop', 'mining', 'reward'));

-- Ties the rows of one operation: the two legs of a swap or of a transfer share the value, and
-- a received quantity carries the id of its income event.
ALTER TABLE trade ADD COLUMN link_id TEXT;
CREATE INDEX trade_link ON trade (link_id) WHERE link_id IS NOT NULL;

-- Type of a crypto asset for the tax report (Brazil, Bens e Direitos group 08). NULL means
-- automatic: Bitcoin, stablecoin or altcoin by the ticker. NFTs and other tokens are chosen by
-- hand.
ALTER TABLE asset ADD COLUMN crypto_kind TEXT
    CHECK (crypto_kind IN ('bitcoin', 'altcoin', 'stablecoin', 'nft', 'other'));
