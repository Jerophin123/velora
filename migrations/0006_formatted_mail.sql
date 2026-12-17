-- Which version of VELORA's reading of HTML made the stored text and HTML. Older ones lost style sheets
-- and the colours of the page, so those messages are read again from their file when they are opened.
ALTER TABLE message_bodies ADD COLUMN reading INTEGER NOT NULL DEFAULT 0;
