import { it, expect, vi, afterEach } from 'vitest'
import { clearMocks, mockIPC } from '@tauri-apps/api/mocks'
import { api, demo, type PlanRequest } from './model'
import { defaultQuery } from './format'

afterEach(() => {
  clearMocks()
  vi.unstubAllGlobals()
})
it('sends typed arguments and no execution instruction to the native planner', async () => {
  vi.stubGlobal('window', {})
  expect(demo).toBe(false)
  const calls: unknown[] = []
  mockIPC((cmd, args) => {
    calls.push([cmd, args])
  })
  const root = 'C:\\Example'
  const q = defaultQuery(root)
  const req: PlanRequest = {
    root,
    group: 'type',
    mode: 'cleanup',
    paths: [],
    offset: 0,
    limit: 50,
    target: null,
  }
  await api.query(q)
  await api.plan(req)
  await api.start(root, 'scan')
  await api.control('cancel')
  expect(calls).toEqual([
    ['query', { q }],
    ['plan', req],
    ['start', { root, task: 'scan' }],
    ['control', { action: 'cancel' }],
  ])
})
it('reports a real IPC error without substituting fixtures', async () => {
  vi.stubGlobal('window', {})
  mockIPC(() => Promise.reject(new Error('Drive unavailable')))
  await expect(api.volumes()).rejects.toThrow('Drive unavailable')
})
