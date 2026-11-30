-- 0003_storage.sql
-- Private Supabase Storage bucket for raw customer .xlsx / .csv files.
-- Path convention: {owner_id}/{site_id}/{file_hash_sha256}_{source_filename}

INSERT INTO storage.buckets (id, name, public, file_size_limit)
VALUES ('consumption-files', 'consumption-files', false, 52428800)
ON CONFLICT (id) DO NOTHING;

CREATE POLICY consumption_files_select_own ON storage.objects
    FOR SELECT
    TO authenticated
    USING (
        bucket_id = 'consumption-files'
        AND (storage.foldername(name))[1] = (SELECT auth.uid()::text)
    );

CREATE POLICY consumption_files_insert_own ON storage.objects
    FOR INSERT
    TO authenticated
    WITH CHECK (
        bucket_id = 'consumption-files'
        AND (storage.foldername(name))[1] = (SELECT auth.uid()::text)
    );

CREATE POLICY consumption_files_update_own ON storage.objects
    FOR UPDATE
    TO authenticated
    USING (
        bucket_id = 'consumption-files'
        AND (storage.foldername(name))[1] = (SELECT auth.uid()::text)
    )
    WITH CHECK (
        bucket_id = 'consumption-files'
        AND (storage.foldername(name))[1] = (SELECT auth.uid()::text)
    );

CREATE POLICY consumption_files_delete_own ON storage.objects
    FOR DELETE
    TO authenticated
    USING (
        bucket_id = 'consumption-files'
        AND (storage.foldername(name))[1] = (SELECT auth.uid()::text)
    );
