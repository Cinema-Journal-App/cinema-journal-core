import { RemoteTransport } from './RemoteTransport';
import * as core from 'libyingjian_ohos.so';

interface Row {
  title: string;
  updatedAt: number;
}

interface Snapshot {
  schema: number;
  records: Row[];
}

interface BackupSettings {
  omdbKey: string;
}

interface Imported {
  isFullBackup: boolean;
  records: Row[];
  settings: BackupSettings;
}

interface Spend {
  total: number;
}

interface Stats {
  totalScreenings: number;
  spending: Spend[];
}

interface ConfigChange {
  accountChanged: boolean;
  invalidateSync: boolean;
  payload: Snapshot;
}

interface Poster {
  title: string;
}

interface SearchResult {
  best: Poster;
}

interface Request {
  url: string;
  method: string;
  headers: Record<string, string>;
  body: string;
}

function check(ok: boolean, label: string): void {
  if (!ok) {
    throw new Error(label);
  }
}

export async function smoke(server: string, directory: string): Promise<void> {
  const sample = '{"schema":3,"records":[{"id":"a","title":"影见🎬","cinema":"万达影城","date":"2026.12.17","year":2026,"price":45,"updatedAt":11}]}';
  const passphrase = '共享口令-é';
  const local = core.seedApiKeys(sample, 'tmdb-demo', 'omdb-demo');
  const encrypted = core.encryptText(local, passphrase);
  check(core.decryptText(encrypted, passphrase) === local, 'crypto');
  let rejected = false;
  try {
    core.decryptText(encrypted, 'wrong');
  } catch (err) {
    rejected = (err as Error).message.includes('DecryptFailed');
  }
  check(rejected, 'wrong key');
  const old = sample.replace('影见🎬', '旧标题').replace('11}', '8}');
  const merged = core.mergeSyncPayloads(old, local);
  const snapshot = JSON.parse(merged) as Snapshot;
  check(snapshot.schema === 5 && snapshot.records.length === 1 && snapshot.records[0].title === '影见🎬', 'merge');
  const backup = core.exportFullBackup(merged, '{"tmdbKey":"tmdb-demo","omdbKey":"omdb-demo"}');
  const parsed = JSON.parse(core.parseImport(backup, 'json')) as Imported;
  check(!backup.includes('"apiKeys"') && parsed.isFullBackup && parsed.settings.omdbKey === 'omdb-demo', 'backup');
  const stats = JSON.parse(core.computeStats(JSON.stringify(parsed.records), 2026)) as Stats;
  check(stats.totalScreenings === 1 && stats.spending[0].total === 45, 'stats');
  const stamped = JSON.parse(core.stampChanges('[]', JSON.stringify(parsed.records), 1700000000000)) as Snapshot;
  check(stamped.records[0].updatedAt === 1700000000000, 'milliseconds');

  const config = '{"url":"https://example.org","username":"test","password":"test","passphrase":"共享口令-é"}';
  const switched = core.applySyncConfig(merged, config, config.replace('example.org', 'other.example'), '', '');
  const change = JSON.parse(switched) as ConfigChange;
  check(change.accountChanged && change.invalidateSync && change.payload.schema === 3, 'config');
  core.localStoreSave(directory, merged);
  check(core.localStoreLoad(directory, true, 'tmdb-demo', 'omdb-demo') === merged, 'local store');
  const missing = JSON.parse(core.localStoreLoad(directory, true, '', '')) as Snapshot;
  check(missing.schema === 3, 'missing keys');
  const tmdb = async (request: string): Promise<string> => {
    const req = JSON.parse(request) as Request;
    check(req.url.includes('search/movie?api_key=test'), 'search endpoint');
    const data = '{"results":[{"id":7,"title":"影见","poster_path":"/7.jpg"}]}';
    return '{"status":200,"body":' + JSON.stringify(data) + '}';
  };
  const film = await core.serviceRequest('{"action":"search","key":"test","title":"影见"}', tmdb);
  check((JSON.parse(film) as SearchResult).best.title === '影见', 'TMDB');
  let upload = '';
  const send = async (request: string): Promise<string> => {
    const req = JSON.parse(request) as Request;
    switch (req.method) {
      case 'MKCOL':
        return '{"status":405}';
      case 'GET':
        return '{"status":404}';
      case 'PUT':
        check(req.headers['If-None-Match'] === '*', 'condition');
        upload = req.body;
        return '{"status":201}';
      default:
        throw new Error('Unexpected method');
    }
  };
  let cancelled = false;
  try {
    await core.webdavSync(config, merged, send, (): boolean => true);
  } catch (err) {
    cancelled = (err as Error).message.includes('Cancelled');
  }
  check(cancelled && upload.length === 0, 'cancel');
  const synced = await core.webdavSync(config, merged, send, (): boolean => false);
  check(!synced.includes('"apiKeys"') && core.decryptText(upload, passphrase) === synced, 'upload');

  if (server) {
    const session = new RemoteTransport();
    const network = (request: string): Promise<string> => session.send(request);
    const realConfig = config.replace('https://example.org', server);
    try {
      const first = await core.webdavSync(realConfig, merged, network, (): boolean => false);
      const edited = core.stampChanges(first, JSON.stringify(parsed.records).replace('影见🎬', '新片名'), 1700000000000);
      const second = await core.webdavSync(realConfig, edited, network, (): boolean => false);
      const pulled = await core.webdavSync(realConfig, '[]', network, (): boolean => false);
      check(pulled === second && pulled.includes('新片名'), 'WebDAV round trip');

      // 核心按坚果云地址选择条件写入规则，测试请求只发到本机。
      const origin = 'https://dav.jianguoyun.com';
      const nutstore = '{"url":"https://dav.jianguoyun.com/dav/","username":"test","password":"test","passphrase":"共享口令-é","syncAPIKeys":true}';
      const loopback = (request: string): Promise<string> => {
        const req = JSON.parse(request) as Request;
        check(req.url.startsWith(origin + '/dav/'), 'Nutstore path');
        req.url = server + req.url.slice(origin.length);
        return session.send(JSON.stringify(req));
      };
      const keyed = core.seedApiKeys(pulled, 'tmdb-demo', '');
      check(await core.webdavSync(nutstore, keyed, loopback, (): boolean => false) === keyed, 'Nutstore update');
      check(await core.webdavSync(nutstore, '[]', loopback, (): boolean => false) === keyed, 'Nutstore pull');
    } finally {
      session.close();
    }
  }
}
