-- Rows as schema version 1 wrote them. Used to test upgrades.
INSERT INTO spaces VALUES ('s1', 'Old space', '', '2026-01-01T00:00:00.000Z', '2026-01-01T00:00:00.000Z');
INSERT INTO providers VALUES ('p1', 'Local', 'openai', 'http://localhost:11434/v1', 'small', '["small","large"]', '{}', NULL, '2026-01-01T00:00:00.000Z', '2026-01-01T00:00:00.000Z');
INSERT INTO simulations (id, space_id, name, status, config, progress, usage, created_at, updated_at)
VALUES ('sim1', 's1', 'Old run', 'completed', '{"question":"Will it land?","rounds":1}', '{"phase":"done"}', '{"calls":4}', '2026-01-01T00:00:00.000Z', '2026-01-01T00:00:00.000Z');
INSERT INTO agents VALUES ('a1', 'sim1', 0, 'Ada', 40, 'Baker', 'Leeds', '[]', 'Bakes.', 0.5, 0.5, NULL);
INSERT INTO agents VALUES ('a2', 'sim1', 1, 'Ben', 30, 'Driver', 'Leeds', '[]', 'Drives.', 0.5, 0.5, NULL);
INSERT INTO follows VALUES ('a1', 'a2');
INSERT INTO posts VALUES ('post1', 'sim1', 1, 0, 'a1', 'post', NULL, 'I like it.', NULL);
INSERT INTO posts VALUES ('post2', 'sim1', 2, 1, 'a2', 'reply', 'post1', 'I do not.', NULL);
INSERT INTO agent_states VALUES ('a1', 'baseline', 0, 0.67, 0.5, 'hopeful', 0.5, 'post', '{}', 'I like it.');
INSERT INTO agent_states VALUES ('a2', 'baseline', 0, -0.67, -0.5, 'skeptical', 0.5, 'post', '{}', 'I do not.');
