-- A collection keeps its folders, also while no document is left in one.
CREATE TABLE knowledge_folders(
  knowledge_id TEXT NOT NULL REFERENCES knowledge(id) ON DELETE CASCADE,
  folder_id TEXT NOT NULL REFERENCES folders(id) ON DELETE CASCADE,
  PRIMARY KEY(knowledge_id, folder_id));
CREATE INDEX knowledge_folders_folder ON knowledge_folders(folder_id);
INSERT INTO knowledge_folders SELECT DISTINCT knowledge_id, folder_id FROM knowledge_sources WHERE folder_id IS NOT NULL;
