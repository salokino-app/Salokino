-- Walk the relative path to its last component, including pre-migration rows.
CREATE VIEW browse_filename AS
SELECT id, (
    WITH RECURSIVE parts(name) AS (
        SELECT replace(path, char(92), '/')
        UNION ALL
        SELECT substr(name, instr(name, '/') + 1) FROM parts WHERE instr(name, '/') > 0
    )
    SELECT name FROM parts WHERE instr(name, '/') = 0
) AS name FROM media_file;

CREATE VIRTUAL TABLE browse_title USING fts5(filename, title);
INSERT INTO browse_title(rowid, filename) SELECT id, name FROM browse_filename;

CREATE TRIGGER browse_file_insert AFTER INSERT ON media_file BEGIN
    INSERT INTO browse_title(rowid, filename)
    SELECT id, name FROM browse_filename WHERE id = new.id;
END;
CREATE TRIGGER browse_file_rename AFTER UPDATE OF path ON media_file BEGIN
    UPDATE browse_title SET filename = (SELECT name FROM browse_filename WHERE id = new.id)
    WHERE rowid = new.id;
END;
CREATE TRIGGER browse_file_delete AFTER DELETE ON media_file BEGIN
    DELETE FROM browse_title WHERE rowid = old.id;
END;

-- Recognised titles (#28, version 2) are searchable next to the file name.
CREATE TRIGGER browse_match_insert AFTER INSERT ON media_metadata BEGIN
    UPDATE browse_title SET title = new.title WHERE rowid = new.file_id;
END;
CREATE TRIGGER browse_match_update AFTER UPDATE OF title ON media_metadata BEGIN
    UPDATE browse_title SET title = new.title WHERE rowid = new.file_id;
END;
CREATE TRIGGER browse_match_delete AFTER DELETE ON media_metadata BEGIN
    UPDATE browse_title SET title = NULL WHERE rowid = old.file_id;
END;
UPDATE browse_title SET title = d.title FROM media_metadata d WHERE browse_title.rowid = d.file_id;
