import { modelChoices, availableModels, CUSTOM_BASE_STORAGE } from './vision'
import { filmRatings } from './ratings'
import { searchPlaces } from './viewingMap'
import { expect, it, vi } from 'vitest'
import { readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { encryptText, decryptText } from './syncCrypto'
import { parseSyncPayload, mergeSyncPayloads } from './records'
import { applyPreferences, fullBackup, parseBackup } from './backup'

it('Rust ↔ Web · schema 5 / yingjian-backup', async () => {
  const dir = process.env.EXCHANGE_DIR!
  const read = (name: string) => readFileSync(join(dir, 'rust.' + name), 'utf8')
  const write = (name: string, text: string) => writeFileSync(join(dir, 'web.' + name), text)
  const places = JSON.parse(read('coordinates.json')).map((sample: unknown) => parseSyncPayload(sample))
  const fromIOS = JSON.parse(readFileSync(join(dir, 'ios.coordinates.json'), 'utf8'))
  expect(fromIOS.map((sample: unknown) => parseSyncPayload(sample))).toEqual(places)
  write('coordinates.json', JSON.stringify(places))
  const pass = '口令-test 🎬'
  const clear = await decryptText(read('snapshot.json.enc'), pass)
  expect(clear).toEqual(read('json'))
  const payload = parseSyncPayload(JSON.parse(clear))
  expect(payload.schema).toBe(5)
  expect(payload.apiKeys).toEqual({tmdb: {value:'sync-only',updatedAt:22},omdb:{value:'',updatedAt:21}})
  const file = parseBackup(JSON.parse(read('backup.json')))
  expect(file.full).toBe(true)
  expect(file.dropped).toBe(0)
  expect(file.schema).toBe(4)
  expect(file.apiKeys).toBeUndefined()
  for (const key of ['records', 'tombstones', 'posters', 'cinemaCorrections'] as const)
    expect(file[key]).toEqual(payload[key])
  expect(file.settings).toEqual(JSON.parse(read('settings.json')))
  expect(file.settings).toMatchObject({
    tmdbKey: 'tmdb-backup-key', omdbKey: 'omdb-backup-key', ticketAliases: {cinemas: {'百老匯':'百老汇'}}
  })

  const store = new Map<string,string>()
  vi.stubGlobal('localStorage',{getItem:(k:string) => store.get(k) ?? null, setItem:(k:string,v:string) => store.set(k,v)})
  applyPreferences({visionMode:'cloud',visionProvider:'qwen',visionModels:{qwen:'test-vl'},
    homeLayout:'tickets',ignoredCinemaMerges:['A|B'],ticketAliases:{titles:{a:'A'},halls:{},cinemas:{}},
    tmdbKey:'tmdb-backup-key',omdbKey:'omdb-backup-key'})
  const remote = parseSyncPayload({schema:5,records: [{id:'r1',title:'流浪地球 2 🎬',date:'2026.1.1',format:'2D',price:59,updatedAt:30}],
    tombstones:[{id:'gone',deletedAt:10}],cinemaCorrections:{'杭州\n影院':{updatedAt:50}},
    posters:{'A|2025':{match:null,updatedAt:15}},apiKeys:{tmdb:{value:'top-level-key',updatedAt:99}}})
  const text = JSON.stringify(remote)
  write('json',text)
  write('snapshot.json.enc',await encryptText(text, pass))
  vi.useFakeTimers().setSystemTime(new Date('2026-12-19T01:00:00Z'))
  write('backup.json',JSON.stringify(fullBackup(remote)))
  vi.useRealTimers()
  const b = parseSyncPayload({...remote,records:[{...remote.records[0],title:'阿飞正传',cinema:'Z'}]})
  write('merge.json',JSON.stringify([{a:remote,b,merged:mergeSyncPayloads(remote,b)}]))

  store.set(CUSTOM_BASE_STORAGE,'https://old.example/v1')
  store.set('movie-db-custom-key','demo-private')
  const current = fullBackup(remote).settings
  const imported = {
    visionCustomBaseURL:'https://new.example/v1', tmdbKey:'  ', omdbKey:' new-omdb ',
    visionModels:{qwen:' new-model '}, ignoredCinemaMerges:['A|B','B|C'],
    ticketAliases:{titles:{a:'A2'},cinemas:{'萬達':'万达'},halls:{}}
  }
  const {keepGateway} = applyPreferences(imported)
  expect(keepGateway).toBe(true)
  write('preferences.json',JSON.stringify({ current, imported, keepGateway, expected:fullBackup(remote).settings }))

  const rawIds = ['text-10','test-vl','test-vl','tts-1','suggested','qwen3','embedding','text-2',
    'Gpt-4','claude','kimi-k2.5','whisper','rerank','moderation','flash','  ','']
  const recommended = ['suggested']
  vi.stubGlobal('fetch',vi.fn(async () => Response.json({data:rawIds.map(id => ({id}))})))
  const signal = new AbortController().signal
  const ids = await availableModels('https://example.com/v1',' k ',signal)
  write('models.json',JSON.stringify({rawIds,recommended,ids,choices:modelChoices(ids,recommended)}))

  const response = {features:[
    {properties:{name:'台北',country:'中国',state:'台湾',city:'台北',type:'city'},geometry:{coordinates:[121.5,25.0]}},
    {properties:{name:'万达影城',country:'中国',state:'上海',city:'上海',street:'西藏中路',housenumber:'18号',type:'house'},geometry:{coordinates:[121.46,31.23]}},
    {properties:{name:'浦东新区',city:'上海',type:'district'},geometry:{coordinates:[121.60,31.19]}},
    {properties:{city:'上海'},geometry:{coordinates:[121.4,31.3]}},
  ]}
  const query = '万达 影城'
  const center = {latitude:31.2,longitude:121.55}
  const get = vi.fn(async (_url:string) => Response.json(response))
  vi.stubGlobal('fetch',get)
  const all = await searchPlaces(query, signal, center)
  const cities = await searchPlaces(query, signal, center, true)
  write('places.json', JSON.stringify({query,center,url:get.mock.calls[0][0],response,all,cities}))
  const movie = { vote_count: 5, vote_average: 8.38, imdb_id: 'tt0111161' }
  const reviews = { Response: 'True', Ratings: [
    { Source: 'Internet Movie Database', Value: '9.3/10' },
    { Source: 'Rotten Tomatoes', Value: '89%' },
    { Source: 'Metacritic', Value: '82/100' }
  ] }
  const urls: string[] = []
  vi.stubGlobal('fetch',async (url:string) => {
    urls.push(url)
    return Response.json(urls.length === 1 ? movie : reviews)
  })
  const expected = await filmRatings(278, signal)
  expect(expected).toHaveLength(4)
  write('reviews.json',JSON.stringify({ movie, reviews, urls, expected }))
  vi.unstubAllGlobals()
})
