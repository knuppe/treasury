-- Brazil's consumption tax reform (CBS and IBS, LC 214/2025): what the invoice itemizes.
-- From 2027 on the NF-e/NFC-e XML carries, per item, the NCM, the official classification
-- (`cClassTrib`) and the amounts of CBS, IBS and Imposto Seletivo, and in the totals the tax
-- refunded on the invoice itself (the cashback given as a discount). All amounts in cents;
-- NULL means the invoice does not itemize them (every receipt before the reform, and the ones
-- read from a page or a photo that does not show them).
ALTER TABLE receipt ADD COLUMN cbs_total INTEGER;
ALTER TABLE receipt ADD COLUMN ibs_total INTEGER;
ALTER TABLE receipt ADD COLUMN selective_total INTEGER;
ALTER TABLE receipt ADD COLUMN tax_refund INTEGER;
-- Whether the invoice identifies the buyer (it counts for the cashback). Only yes or no: the
-- CPF itself is never read nor stored.
ALTER TABLE receipt ADD COLUMN buyer_identified INTEGER CHECK (buyer_identified IN (0, 1));

ALTER TABLE receipt_item ADD COLUMN ncm TEXT;
ALTER TABLE receipt_item ADD COLUMN tax_class TEXT;
ALTER TABLE receipt_item ADD COLUMN cbs INTEGER;
ALTER TABLE receipt_item ADD COLUMN ibs INTEGER;
ALTER TABLE receipt_item ADD COLUMN selective INTEGER;
