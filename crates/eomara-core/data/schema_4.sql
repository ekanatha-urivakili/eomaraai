-- The tools of a server as the owner saw them. A tool that is missing here, or has another digest, always asks.
CREATE TABLE plugin_tools(plugin_id TEXT NOT NULL REFERENCES plugins(id) ON DELETE CASCADE, name TEXT NOT NULL, digest TEXT NOT NULL,
  permission TEXT CHECK(permission IN ('allow','ask','block')), seen_at TEXT NOT NULL, PRIMARY KEY(plugin_id, name));
