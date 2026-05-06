import { normalizeStoredProfile } from "../workbenchBootstrap";
import type { RawDatasetRecord, StoredProfile } from "../types";

const DB_NAME = "tableout-workbench";
const DB_VERSION = 3;
const RAW_DATASETS_STORE = "raw_datasets_v2";
const LEGACY_RAW_DATASETS_STORE = "raw_datasets";
const STORED_PROFILES_STORE = "stored_profiles";
const WORKBENCH_PREFERENCES_STORE = "workbench_preferences";
const DEFAULT_DATASET_CONTEXT_KEY = "default_dataset_context_id";

function normalizeLegacyRawDataset(record: Partial<RawDatasetRecord> & { datasetName?: string }): RawDatasetRecord {
  const datasetName = record.datasetName ?? "IMPORTED";
  const datasetId = record.datasetId ?? datasetName;
  const versionNumber = record.versionNumber ?? 1;
  const datasetContextId = record.datasetContextId ?? `${datasetId}::v${versionNumber}`;

  return {
    datasetContextId,
    datasetId,
    datasetName,
    versionNumber,
    rawDataRef: record.rawDataRef ?? `indexeddb://raw_datasets/${datasetContextId}.raw`,
    profileName: record.profileName ?? `${datasetContextId}.profile`,
    fileName: record.fileName ?? `${datasetName.toLowerCase()}.csv`,
    csvText: record.csvText ?? "",
    importedAt: record.importedAt ?? new Date(0).toISOString(),
  };
}

function openDatabase(): Promise<IDBDatabase> {
  return new Promise((resolve, reject) => {
    const request = window.indexedDB.open(DB_NAME, DB_VERSION);

    request.onerror = () => reject(request.error);
    request.onupgradeneeded = () => {
      const database = request.result;

      if (!database.objectStoreNames.contains(RAW_DATASETS_STORE)) {
        const nextStore = database.createObjectStore(RAW_DATASETS_STORE, {
          keyPath: "datasetContextId",
        });

        if (database.objectStoreNames.contains(LEGACY_RAW_DATASETS_STORE)) {
          const legacyStore = request.transaction?.objectStore(LEGACY_RAW_DATASETS_STORE);
          const cursorRequest = legacyStore?.openCursor();

          cursorRequest?.addEventListener("success", () => {
            const cursor = cursorRequest.result;
            if (!cursor) {
              return;
            }

            nextStore.put(normalizeLegacyRawDataset(cursor.value as Partial<RawDatasetRecord>));
            cursor.continue();
          });
        }
      }

      if (!database.objectStoreNames.contains(STORED_PROFILES_STORE)) {
        database.createObjectStore(STORED_PROFILES_STORE, { keyPath: "profile_name" });
      }

      if (!database.objectStoreNames.contains(WORKBENCH_PREFERENCES_STORE)) {
        database.createObjectStore(WORKBENCH_PREFERENCES_STORE, { keyPath: "key" });
      }
    };
    request.onsuccess = () => resolve(request.result);
  });
}

function transact<T>(
  storeName: string,
  mode: IDBTransactionMode,
  operation: (store: IDBObjectStore) => IDBRequest<T>,
): Promise<T> {
  return openDatabase().then(
    (database) =>
      new Promise<T>((resolve, reject) => {
        const transaction = database.transaction(storeName, mode);
        const store = transaction.objectStore(storeName);
        const request = operation(store);

        request.onerror = () => reject(request.error);
        request.onsuccess = () => resolve(request.result);
      }),
  );
}

export async function saveRawDataset(record: RawDatasetRecord): Promise<void> {
  await transact(RAW_DATASETS_STORE, "readwrite", (store) =>
    store.put(normalizeLegacyRawDataset(record)),
  );
}

export async function saveRawDatasets(records: RawDatasetRecord[]): Promise<void> {
  for (const record of records) {
    await saveRawDataset(record);
  }
}

export async function getRawDataset(datasetContextId: string): Promise<RawDatasetRecord | undefined> {
  const result = await transact<RawDatasetRecord | undefined>(
    RAW_DATASETS_STORE,
    "readonly",
    (store) => store.get(datasetContextId),
  );
  return result ? normalizeLegacyRawDataset(result) : undefined;
}

export async function listRawDatasets(): Promise<RawDatasetRecord[]> {
  const result = await transact<RawDatasetRecord[]>(
    RAW_DATASETS_STORE,
    "readonly",
    (store) => store.getAll(),
  );
  return (result ?? []).map((record) => normalizeLegacyRawDataset(record));
}

export async function deleteRawDataset(datasetContextId: string): Promise<void> {
  await transact(RAW_DATASETS_STORE, "readwrite", (store) => store.delete(datasetContextId));
}

export async function saveStoredProfile(profile: StoredProfile): Promise<void> {
  // 统一在 registry 层归一化，避免组件和运行时反复兼容历史 profile 结构。
  await transact(STORED_PROFILES_STORE, "readwrite", (store) =>
    store.put(normalizeStoredProfile(profile)),
  );
}

export async function getStoredProfile(
  profileName: string,
): Promise<StoredProfile | undefined> {
  const result = await transact<StoredProfile | undefined>(
    STORED_PROFILES_STORE,
    "readonly",
    (store) => store.get(profileName),
  );
  return result ? normalizeStoredProfile(result) : undefined;
}

export async function listStoredProfiles(): Promise<StoredProfile[]> {
  const result = await transact<StoredProfile[]>(
    STORED_PROFILES_STORE,
    "readonly",
    (store) => store.getAll(),
  );
  return (result ?? []).map(normalizeStoredProfile);
}

export async function deleteStoredProfile(profileName: string): Promise<void> {
  await transact(STORED_PROFILES_STORE, "readwrite", (store) => store.delete(profileName));
}

export async function saveDefaultDatasetContextId(datasetContextId: string | null): Promise<void> {
  await transact(WORKBENCH_PREFERENCES_STORE, "readwrite", (store) =>
    datasetContextId
      ? store.put({ key: DEFAULT_DATASET_CONTEXT_KEY, value: datasetContextId })
      : store.delete(DEFAULT_DATASET_CONTEXT_KEY),
  );
}

export async function getDefaultDatasetContextId(): Promise<string | null> {
  const result = await transact<{ key: string; value: string } | undefined>(
    WORKBENCH_PREFERENCES_STORE,
    "readonly",
    (store) => store.get(DEFAULT_DATASET_CONTEXT_KEY),
  );
  return result?.value ?? null;
}

export async function clearWorkbenchRegistry(): Promise<void> {
  await transact(RAW_DATASETS_STORE, "readwrite", (store) => store.clear());
  await transact(STORED_PROFILES_STORE, "readwrite", (store) => store.clear());
  await transact(WORKBENCH_PREFERENCES_STORE, "readwrite", (store) => store.clear());
}
