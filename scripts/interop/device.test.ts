import { expect, it } from 'vitest'
import { readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { decryptText, encryptText } from './syncCrypto'
import { mergeSyncPayloads, parseSyncPayload } from './records'
import { parseBackup } from './backup'

it('Android → HarmonyOS → iOS → Web · 完整备份和交替编辑', async () => {
  const dir = process.env.EXCHANGE_DIR!
  const read = (name: string) => readFileSync(join(dir, name), 'utf8')
  const open = async (name: string) =>
    parseSyncPayload(JSON.parse(await decryptText(read(name + '.json.enc'), 'journal-test')))
  const original = parseBackup(JSON.parse(read('ios.backup.json')))
  let merged = await open('ios.edit')
  for (const platform of ['android', 'harmony']) {
    const raw = JSON.parse(read(platform + '.backup.json'))
    const file = parseBackup(raw)
    expect(file).toMatchObject({full: true, dropped: 0, schema: 4, settings: original.settings})
    expect(raw).not.toHaveProperty('apiKeys')
    expect(file.records.map(row => ({...row, updatedAt: 0})))
      .toEqual(original.records.map(row => ({...row, updatedAt: 0})))
    const remote = await open(platform + '.snapshot')
    expect(remote.schema).toBe(5)
    expect(remote.apiKeys?.tmdb?.value).toBe(original.settings?.tmdbKey)
    expect(remote.apiKeys?.omdb?.value).toBe(original.settings?.omdbKey)
    for (const key of ['tombstones', 'posters', 'cinemaCorrections'] as const) {
      expect(file[key]).toEqual(original[key])
      expect(remote[key]).toEqual(original[key])
    }
    merged = mergeSyncPayloads(merged, remote)
  }
  expect(merged.records.find(row => row.id === 'id-1')).toMatchObject({date: '2024.03.?', note: 'iOS 写入'})
  const second = merged.records.find(row => row.id === 'id-2')!
  second.note = 'Web 写入'
  second.updatedAt++
  const envelope = await encryptText(JSON.stringify(merged), 'journal-test')
  writeFileSync(join(dir, 'web.edit.json.enc'), envelope)

  const removed = await open('deleted.snapshot')
  const restored = await open('restored.snapshot')
  const tombstone = removed.tombstones.find(row => row.id === 'id-2')!
  expect(removed.records.map(row => row.id)).toEqual(['id-1'])
  expect(mergeSyncPayloads(merged, removed)).toEqual(removed)
  expect(mergeSyncPayloads(removed, restored)).toEqual(restored)
  const recovered = restored.records.find(row => row.id === 'id-2')!
  expect(recovered.updatedAt).toBeGreaterThan(tombstone.deletedAt)
  expect({...recovered, updatedAt: second.updatedAt}).toEqual(second)
  for (const key of ['tombstones', 'posters', 'cinemaCorrections', 'apiKeys'] as const)
    expect(restored[key]).toEqual(merged[key])
})

it('四城影院校正 · 双端备份和恢复自动匹配', async () => {
  const dir = process.env.EXCHANGE_DIR!
  const read = (name: string) => readFileSync(join(dir, name), 'utf8')
  const open = async (name: string) =>
    parseSyncPayload(JSON.parse(await decryptText(read(name + '.enc'), 'journal-test')))
  const pins = await open('android.venues')
  const reset = await open('harmony.reset')
  const reference = parseSyncPayload(JSON.parse(read('rust.coordinates.json'))[0]).cinemaCorrections!
  const merged = mergeSyncPayloads(pins, reset)
  expect(merged.cinemaCorrections).toEqual(reset.cinemaCorrections)
  expect(Object.keys(reference)).toHaveLength(4)
  for (const platform of ['android', 'harmony']) {
    const file = parseBackup(JSON.parse(read(platform + '.venues.json')))
    expect(file).toMatchObject({full: true, dropped: 0, schema: 4})
    expect(file.records).toEqual(pins.records)
    for (const [key, expected] of Object.entries(reference)) {
      const point = pins.cinemaCorrections![key]
      const after = merged.cinemaCorrections![key]
      expect(point.location).toEqual(expected.location)
      expect(file.cinemaCorrections![key].location).toEqual(expected.location)
      if (key === '北京\n中国电影资料馆艺术影院') {
        expect(after.location).toBeUndefined()
        expect(after.updatedAt).toBeGreaterThan(point.updatedAt)
      } else {
        expect(after).toEqual(point)
      }
    }
  }
})

it('旧备份离线编辑 · 两端内测版重启后重新导出', async () => {
  const read = (file: string) => readFileSync(join(process.env.EXCHANGE_DIR!, file), 'utf8')
  const open = async (name: string) =>
    parseSyncPayload(JSON.parse(await decryptText(read(name), 'journal-test')))
  const created = await open('android.create.enc')
  const combined = await open('harmony.merge.enc')
  expect(created.records).toHaveLength(2)
  expect(combined.records).toHaveLength(3)
  expect(combined.records.find(row => row.id === 'id-2')).toMatchObject({price: 65, currency: 'HKD'})
  expect(combined.records.find(row => row.id === 'r1')?.date).toBe('2026.01.?')
  for (const platform of ['android', 'harmony']) {
    const file = parseBackup(JSON.parse(read(platform + '.release.json')))
    expect(file).toMatchObject({full: true, dropped: 0, schema: 4,
      settings: {tmdbKey: 'tmdb-backup-key', omdbKey: 'omdb-backup-key'}})
    for (const key of ['records', 'tombstones', 'posters', 'cinemaCorrections'] as const)
      expect(file[key]).toEqual(combined[key])
  }
})
