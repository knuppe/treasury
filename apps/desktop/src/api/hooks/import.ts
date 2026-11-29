/** Hooks de `import.*`: detectar, prévia, gravar e lotes importados. */
import type { CsvPreset } from '../generated/CsvPreset';
import type { DetectArgs } from '../generated/DetectArgs';
import type { DetectResult } from '../generated/DetectResult';
import type { ImportBatch } from '../generated/ImportBatch';
import type { ImportCommitArgs } from '../generated/ImportCommitArgs';
import type { ImportPreview } from '../generated/ImportPreview';
import type { ImportPreviewArgs } from '../generated/ImportPreviewArgs';
import type { ImportResult } from '../generated/ImportResult';
import type { ListBatchesArgs } from '../generated/ListBatchesArgs';
import type { MigrateCommitArgs } from '../generated/MigrateCommitArgs';
import type { MigrateDetect } from '../generated/MigrateDetect';
import type { MigrateDetectArgs } from '../generated/MigrateDetectArgs';
import type { MigratePlan } from '../generated/MigratePlan';
import type { MigratePlanArgs } from '../generated/MigratePlanArgs';
import type { MigratePreview } from '../generated/MigratePreview';
import type { MigratePreviewArgs } from '../generated/MigratePreviewArgs';
import type { MigrateResult } from '../generated/MigrateResult';
import { call } from '../client';
import { useCore, useCoreMutation } from './coreQuery';

export const usePresets = () =>
  useCore<CsvPreset[]>('import', 'list_presets', {}, { staleTime: Infinity });

export const useImportBatches = (args: ListBatchesArgs = {}) =>
  useCore<ImportBatch[]>('import', 'list_batches', args);

/** Etapas do assistente: chamadas diretas (o arquivo não vai para o cache). */
export const detectImport = (args: DetectArgs) => call<DetectResult>('import.detect', args);

export const previewImport = (args: ImportPreviewArgs) =>
  call<ImportPreview>('import.preview', args);

export const useCommitImport = () =>
  useCoreMutation<ImportCommitArgs, ImportResult>('import.commit', { affects: ['ledger'] });

/** History from another app (docs/migration-from-another-app.md): direct calls per step. */
export const migrateDetect = (args: MigrateDetectArgs) =>
  call<MigrateDetect>('import.migrate_detect', args);

export const migratePlan = (args: MigratePlanArgs) =>
  call<MigratePlan>('import.migrate_plan', args);

export const migratePreview = (args: MigratePreviewArgs) =>
  call<MigratePreview>('import.migrate_preview', args);

export const useMigrateCommit = () =>
  useCoreMutation<MigrateCommitArgs, MigrateResult>('import.migrate_commit', {
    affects: ['ledger'],
  });
