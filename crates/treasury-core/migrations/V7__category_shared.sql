-- House expense category (docs/household-settlement.md): what is spent in a category marked here
-- is the house's and enters the monthly settlement between members. The family marks it in
-- Settings › Categories or in the settlement setup; nothing is marked by default.
ALTER TABLE category ADD COLUMN shared INTEGER NOT NULL DEFAULT 0 CHECK (shared IN (0, 1));
