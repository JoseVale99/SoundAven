-- Apply once to the soundaven-downloads D1 database.
CREATE TABLE IF NOT EXISTS download_counts (
  version TEXT NOT NULL,
  format TEXT NOT NULL CHECK (format IN ('appimage','deb','rpm','tar.gz')),
  count INTEGER NOT NULL DEFAULT 0 CHECK (count >= 0),
  PRIMARY KEY (version, format)
) WITHOUT ROWID;
