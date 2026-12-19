import { useId, useEffect, useRef, useState } from 'react'
import {
  Sun,
  CloudSun,
  Cloud,
  CloudDrizzle,
  CloudRain,
  CloudLightning,
  CloudFog,
  ArrowUpRight,
  ChevronRight,
  NotebookText,
  HardDrive,
  Share2,
  History,
  Download,
  Wind,
  TriangleAlert,
  X,
} from 'lucide-react'
import { invoke } from '@tauri-apps/api/core'
import { type UI, type Sky, type Volume } from './model'
import { leaf } from './format'
import { changeRoot, navigate } from './state'
import './weather.css'

const skies = {
  clear: Sun,
  cloudy: CloudSun,
  overcast: Cloud,
  rain: CloudDrizzle,
  downpour: CloudRain,
  storm: CloudLightning,
  fog: CloudFog,
}
function title(ui: UI, s: Sky) {
  const labels: Record<Sky, [string, string]> = {
    clear: ['Clear', '晴朗'],
    cloudy: ['Partly cloudy', '多云'],
    overcast: ['Overcast', '阴天'],
    rain: ['Light rain', '小雨'],
    downpour: ['Heavy rain', '暴雨'],
    storm: ['Storm', '风暴'],
    fog: ['Fog', '大雾'],
  }
  return ui.t(...labels[s])
}
function confidence(ui: UI, v: Volume) {
  return v.confidence === 'high'
    ? ui.t('High', '高')
    : v.confidence === 'medium'
      ? ui.t('Medium', '中')
      : v.confidence === 'low'
        ? ui.t('Low', '低')
        : ui.t('Pending', '待积累')
}
function eta(ui: UI, v: Volume) {
  if (v.free === 0) return ui.t('Full', '已满')
  if (!v.confidence) return '—'
  return v.days_left === null
    ? ui.t('No depletion', '暂无趋势')
    : v.days_left > 365
      ? ui.t('Over a year', '超过一年')
      : v.days_left + ui.t(' days', ' 天')
}
const used = (v: Volume) => 100 * (1 - v.free / Math.max(1, v.total))
const signed = (ui: UI, n: number) => (n < 0 ? '−' : n > 0 ? '+' : '') + ui.format(Math.abs(n))
const unavailable = (ui: UI, v: Volume) =>
  !v.recording
    ? ui.t('Local history unavailable', '本地历史不可用')
    : ui.t('Collecting data', '正在积累数据')
const shortTime = (ui: UI, t: number) =>
  new Date(t * 1000).toLocaleTimeString(ui.settings.lang, {
    hour: '2-digit',
    minute: '2-digit',
    hour12: false,
  })
function advice(ui: UI, v: Volume) {
  const { t } = ui
  if (v.anomaly)
    return t(
      'Unusual growth. Check recently changed large files.',
      '空间占用异常增长，建议检查最近变动的大文件。',
    )
  if (v.depletion_alert && v.free)
    return (
      t('Space may run out within ', '预计 ') +
      eta(ui, v) +
      t('. Review large files before migrating.', ' 内耗尽，建议先核对大文件，再安排迁移。')
    )
  if (v.alert || v.sky === 'storm' || v.sky === 'downpour')
    return t(
      'Space is tight. Start with large files on this drive.',
      '可用空间紧张，建议优先检查本盘大文件。',
    )
  if (v.sky === 'fog')
    return t(
      'Usage is volatile. Compare scan history before moving files.',
      '空间波动较大，建议先对比历史记录。',
    )
  if (v.growth && v.growth > 0)
    return t('Usage is growing. Check for duplicate files.', '用量持续增长，建议检查重复文件。')
  return t('Keep a regular scan schedule to spot changes.', '建议定期扫描，及时发现空间变化。')
}
// A small, clipped atmospheric landscape. Only the sky layers move.
function Landscape({ sky }: { sky: Sky }) {
  const id = useId().replace(/[^a-zA-Z0-9]/g, '')
  const url = (n: string) => 'url(#' + id + n + ')'
  const rain = ['rain', 'downpour', 'storm'].includes(sky)
  const sun = sky === 'clear' || sky === 'cloudy'
  return (
    <svg
      className={'wx-art ' + sky}
      viewBox="0 0 430 200"
      preserveAspectRatio="xMidYMid slice"
      aria-hidden="true"
    >
      <defs>
        <linearGradient id={id + 'sky'} x1="0" y1="0" x2=".25" y2="1">
          <stop stopColor="#13233b" />
          <stop offset=".55" stopColor={sun ? '#6094c1' : '#465e7d'} />
          <stop offset=".82" stopColor={sun ? '#b3d9ef' : '#91aec3'} />
          <stop offset="1" stopColor="#4c7097" />
        </linearGradient>
        <radialGradient id={id + 'sun'}>
          <stop stopColor="#f9fcff" />
          <stop offset=".28" stopColor="#daf1ff" stopOpacity=".65" />
          <stop offset="1" stopColor="#c8e6ff" stopOpacity="0" />
        </radialGradient>
        <linearGradient id={id + 'shade'} x1="0" y1=".3" x2="1" y2=".4">
          <stop stopColor="#0d1829" stopOpacity=".96" />
          <stop offset=".6" stopColor="#132033" stopOpacity=".48" />
          <stop offset="1" stopColor="#1c2a40" stopOpacity="0" />
        </linearGradient>
        <filter id={id + 'soft'} x="-50%" width="200%" y="-120%" height="340%">
          <feGaussianBlur stdDeviation="6" />
        </filter>
      </defs>
      <path fill={url('sky')} d="M0 0H430V200H0z" />
      {sun && (
        <g className="wx-sun">
          <circle cx="325" cy="75" r="95" fill={url('sun')} />
          <circle cx="325" cy="75" r="19" fill="#f2faff" />
        </g>
      )}
      <g
        className="wx-cloud"
        filter={url('soft')}
        opacity={sun ? (sky === 'clear' ? '.23' : '.6') : '.86'}
      >
        <path
          fill={rain ? '#15253c' : '#d0e3f5'}
          d="M-60 60Q30 50 56 40T132 47Q158 17 207 44Q246 37 285 67Q330 63 332 80Q380 76 461 102L505 110L-60 81Z"
        />
        {!sun && (
          <path
            fill="#263951"
            d="M60 0H517V68Q430 88 386 59Q350 86 296 53Q267 62 247 40Q207 43 155 24Z"
          />
        )}
      </g>
      {sky === 'storm' && (
        <path className="wx-lightning" d="M367 49L338 90L351 86L314 132L343 94L332 96Z" fill="#cfebff" />
      )}
      <path
        fill="#57769a"
        d="M0 92L106 131L168 119L221 143L243 136L248 139L277 123L288 124L315 113L321 115L338 105L348 111L354 111L378 124L402 116L430 122V200H0Z"
      />
      <path
        fill="#395570"
        d="M0 148L104 114L153 146L199 143L255 159L277 150L287 151L332 131L340 133L360 124L376 126L401 106L411 110L430 96V200H0Z"
      />
      <path
        fill="#253f5d"
        d="M0 139L98 110L136 113L148 126L171 131L178 143L205 149L265 163L308 173L430 178V200H0Z"
      />
      <g className="wx-mist" opacity={sky === 'fog' ? '.95' : '.36'} fill="#cee5f6" filter={url('soft')}>
        <ellipse cx="306" cy="155" rx="123" ry={sky === 'fog' ? 18 : 6} />
        <ellipse cx="373" cy="135" rx="80" ry={sky === 'fog' ? 19 : 4} />
      </g>
      <path
        fill="#172a42"
        d="M0 168L193 190L268 183L319 163L340 158L360 150L365 142L381 139L398 128L411 128L430 116V200H0Z"
      />
      <path fill="#102034" d="M0 150L60 145L119 158L212 171L283 191L341 200H0z" />
      {rain && (
        <g className="wx-rain" stroke="#d7edff" strokeWidth=".9" opacity=".4">
          {Array.from({ length: sky === 'rain' ? 44 : 108 }, (_, i) => {
            const x = (i * 127) % 450,
              y = ((i * 73) % 270) - 65
            return <path key={i} d={'M' + x + ' ' + y + 'l-4 12'} />
          })}
        </g>
      )}
      <path fill={url('shade')} d="M0 0H430V200H0z" />
    </svg>
  )
}
function Forecast({ ui, v }: { ui: UI; v: Volume }) {
  const { t } = ui
  return (
    <div className="wx-outlook">
      <div className="wx-line">
        <strong>{t('Five-day outlook', '未来五天')}</strong>
        <span>
          {t('Confidence', '预测可信度')} · {confidence(ui, v)}
        </span>
      </div>
      {!v.forecast.length ? (
        <div className="wx-wait">
          <span className="wx-steps" aria-hidden="true">
            {[0, 1, 2, 3, 4].map((i) => (
              <i key={i} className={i < Math.min(4, v.sample_days) ? 'filled' : ''} />
            ))}
          </span>
          {unavailable(ui, v)}
          <small>
            {!v.recording
              ? t('Check disk identity or local storage', '检查磁盘标识或本地存储')
              : v.sample_days >= 5
                ? t('History span · ', '观测跨度 · ') + v.sample_hours + t(' / 84 h', ' / 84 小时')
                : v.sample_days + t(' / 5 recent days', ' / 5 个近期观测日')}
          </small>
        </div>
      ) : (
        <div className="wx-days">
          {v.forecast.map((d, i) => {
            const Icon = skies[d.sky]
            const day = new Date(v.at * 1000)
            day.setDate(day.getDate() + i + 1)
            return (
              <div key={i} title={title(ui, d.sky) + ' · ' + ui.format(d.free)}>
                <span>{day.toLocaleDateString(ui.settings.lang, { weekday: 'short' })}</span>
                <Icon size={15} />
                <strong>{title(ui, d.sky)}</strong>
                <small>{ui.format(d.free)}</small>
              </div>
            )
          })}
        </div>
      )}
    </div>
  )
}
function Readings({ ui, v }: { ui: UI; v: Volume }) {
  const { t, format } = ui
  return (
    <div className="wx-readings">
      <div className="wx-metrics">
        <div>
          <span>{t('Free space', '剩余空间')}</span>
          <b>{format(v.free)}</b>
        </div>
        <div>
          <span>{t('Used', '空间使用率')}</span>
          <b>{used(v).toFixed(1)}%</b>
        </div>
        <div title={v.since ? ui.date(v.since) : undefined}>
          <span>{t('Free today Δ', '今日可用变化')}</span>
          <b className={v.today !== null && v.today < 0 ? 'wx-loss' : ''}>
            {v.today === null ? '—' : signed(ui, v.today)}
          </b>
        </div>
        <div>
          <span>{t('Time to full', '预计耗尽')}</span>
          <b>{eta(ui, v)}</b>
        </div>
      </div>
      <div
        aria-label={t('Used space', '已用空间')}
        className="wx-meter"
        role="meter"
        aria-valuenow={Math.round(used(v))}
        aria-valuemin={0}
        aria-valuemax={100}
      >
        <i style={{ width: used(v) + '%' }} />
      </div>
      <Forecast ui={ui} v={v} />
    </div>
  )
}
type Panel = 'brief' | 'all' | 'past' | 'share'
const panels = { brief: NotebookText, all: HardDrive, past: History, share: Share2 }
function panelLabel(ui: UI, k: Panel) {
  const { t } = ui
  return {
    brief: t('Daily briefing', '每日简报'),
    all: t('All drives', '全部磁盘'),
    past: t('Weather history', '天气回顾'),
    share: t('Share card', '分享卡片'),
  }[k]
}
// Sharing is a strict allowlist. No path strings, drive labels, dates, identifiers or byte counts.
function ShareCard({ ui, v }: { ui: UI; v: Volume }) {
  const canvas = useRef<HTMLCanvasElement>(null)
  const [notice, setNotice] = useState('')
  const [saving, setSaving] = useState(false)
  const { t } = ui
  const rounded = Math.round(used(v) / 5) * 5
  const weather = title(ui, v.sky)
  const caption = t('Approximate usage', '空间使用率约')
  useEffect(() => {
    const ctx = canvas.current!.getContext('2d')
    if (!ctx) return
    const bg = ctx.createLinearGradient(0, 0, 940, 510)
    bg.addColorStop(0, '#0e1626')
    bg.addColorStop(0.6, '#233f5d')
    bg.addColorStop(1, '#89b6db')
    ctx.fillStyle = bg
    ctx.fillRect(0, 0, 960, 540)
    const light = ctx.createRadialGradient(736, 189, 12, 736, 189, 225)
    light.addColorStop(0, '#effaff')
    light.addColorStop(0.2, '#c4e4ffb0')
    light.addColorStop(1, '#90c2f200')
    ctx.fillStyle = light
    ctx.fillRect(0, 0, 960, 540)
    ctx.fillStyle = '#ecf7ff'
    ctx.beginPath()
    if (v.sky === 'clear' || v.sky === 'cloudy') {
      ctx.arc(736, 189, 42, 0, 2 * Math.PI)
      ctx.fill()
    }
    if (v.sky !== 'clear') {
      ctx.filter = 'blur(15px)'
      ctx.fillStyle = v.sky === 'cloudy' ? '#b0d7ef99' : '#425873de'
      for (let i = 0; i < 15; i++) {
        ctx.beginPath()
        ctx.ellipse(
          505 + i * 36,
          158 + Math.sin(i * 0.4) * 48,
          137,
          22 + Math.sin(i) * 14,
          0,
          0,
          2 * Math.PI,
        )
        ctx.fill()
      }
      ctx.filter = 'none'
    }
    if (['storm', 'rain', 'downpour'].includes(v.sky)) {
      ctx.strokeStyle = '#c4e1fc66'
      ctx.beginPath()
      for (let i = 0; i < 145; i++) {
        const x = 465 + ((i * 137) % 510),
          y = 200 + ((i * 71) % 165)
        ctx.moveTo(x, y)
        ctx.lineTo(x - 5, y + 16)
      }
      ctx.stroke()
    }
    for (let i = 0; i < 4; i++) {
      ctx.fillStyle = ['#536c87', '#384f6a', '#20354e', '#101e31'][i]
      ctx.beginPath()
      ctx.moveTo(0, 540)
      for (let x = 0; x <= 960; x += 4) {
        ctx.lineTo(
          x,
          355 +
            47 * i +
            Math.sin(i * 2 + x * 0.008) * 44 +
            Math.sin(x * 0.024 + 2 * i) * 12 +
            3 * Math.sin(x * 0.105 + i) -
            x * 0.065,
        )
      }
      ctx.lineTo(960, 540)
      ctx.fill()
    }
    ctx.fillStyle = '#c3ddf7'
    ctx.font = '600 25px Inter, sans-serif'
    ctx.fillText('DiskShelf   /   Disk Weather', 55, 70)
    ctx.fillStyle = '#f4f8fb'
    ctx.font = '600 68px Inter, sans-serif'
    ctx.fillText(weather, 52, 215)
    ctx.font = '400 29px Inter, sans-serif'
    ctx.fillText(caption + '  ' + rounded + '%', 56, 273)
  }, [caption, weather, rounded, v.sky])
  const save = async () => {
    setSaving(true)
    setNotice('')
    try {
      const blob = await new Promise<Blob>((resolve, reject) =>
        canvas.current!.toBlob((x) => (x ? resolve(x) : reject()), 'image/png'),
      )
      const png = Array.from(new Uint8Array(await blob.arrayBuffer()))
      if (await invoke<boolean>('save_weather_card', { png }))
        setNotice(t('Weather card saved', '已保存天气卡片'))
    } catch {
      setNotice(t('Save failed. Choose a new PNG name.', '保存失败，请选择新的 PNG 文件名。'))
    } finally {
      setSaving(false)
    }
  }
  return (
    <>
      <canvas
        className="wx-card"
        ref={canvas}
        width="960"
        height="540"
        aria-label={weather + ' · ' + rounded + '%'}
      />
      <p>
        {t(
          'Only the weather and usage rounded to 5% are included. No disk names, paths or identifiers. Nothing is uploaded.',
          '仅含天气和按 5% 取整的使用率，不含盘符、名称、路径或设备标识。仅保存到本地。',
        )}
      </p>
      {notice && <p role="status">{notice}</p>}
      <button className="btn primary" disabled={saving} onClick={save}>
        <Download />
        {t('Save PNG', '保存 PNG')}
      </button>
    </>
  )
}
// Keep gaps in the timeline. Connecting points across missed days would
// make an offline drive look like a continuous, measured trend.
function HistoryTrend({ ui, v }: { ui: UI; v: Volume }) {
  const data = [...v.history].reverse()
  if (data.length < 2) return null
  const first = data[0]
  const last = data[data.length - 1]
  const min = Math.min(...data.map((d) => d.free))
  const max = Math.max(...data.map((d) => d.free))
  const span = last.at - first.at
  if (span <= 0) return null
  const points = data.map((day) => ({
    ...day,
    x: 8 + (544 * (day.at - first.at)) / span,
    y: max === min ? 45 : 80 - (70 * (day.free - min)) / (max - min),
  }))
  const line = points
    .map((d, i) => {
      const consecutive = i > 0 && Date.parse(d.date) - Date.parse(points[i - 1].date) === 86400000
      return (consecutive ? 'L' : 'M') + d.x + ' ' + d.y
    })
    .join(' ')
  return (
    <figure className="wx-trend">
      <figcaption>
        <span>{ui.t('Free space change', '可用空间变化')}</span>
        <b className={last.free < first.free ? 'wx-loss' : ''}>{signed(ui, last.free - first.free)}</b>
      </figcaption>
      <svg viewBox="0 0 560 90" role="img" aria-label={ui.t('Daily free space', '每日可用空间')}>
        <path d="M8 10H552M8 45H552M8 80H552" stroke="var(--line)" strokeDasharray="3 5" />
        <path d={line} stroke="var(--accent)" strokeWidth="2" fill="none" strokeLinejoin="round" />
        {points.map((d) => (
          <circle key={d.date} cx={d.x} cy={d.y} r={d.at === last.at ? 4 : 2.4} fill="var(--accent)">
            <title>
              {d.date} · {ui.format(d.free)}
            </title>
          </circle>
        ))}
      </svg>
      <div>
        <span>
          {first.date} · {ui.format(first.free)}
        </span>
        <span>
          {last.date} · {ui.format(last.free)}
        </span>
      </div>
    </figure>
  )
}
function WeatherPanel({
  ui,
  v,
  tab,
  select,
  close,
}: {
  ui: UI
  v: Volume
  tab: Panel
  select: (tab: Panel) => void
  close: () => void
}) {
  const ref = useRef<HTMLDialogElement>(null)
  useEffect(() => {
    ref.current?.showModal()
  }, [])
  const { t, format, volumes } = ui
  const inFolder = ui.root !== v.root && ui.root.toLowerCase().startsWith(v.root.toLowerCase())
  const Icon = skies[v.sky]
  const target =
    v.alert || v.anomaly || v.sky === 'storm' || v.sky === 'downpour'
      ? 'large'
      : v.sky === 'fog'
        ? 'history'
        : v.growth && v.growth > 0
          ? 'duplicates'
          : 'tasks'
  return (
    <dialog
      ref={ref}
      aria-label={t('Disk Weather', '磁盘天气')}
      className="work-dialog wx-detail"
      onCancel={close}
    >
      <div className="work-heading">
        <Wind />
        <h2>
          {t('Disk Weather', '磁盘天气')} · {leaf(v.root)}
        </h2>
        <div className="spacer" />
        <button className="btn icon" aria-label={t('Close', '关闭')} onClick={close}>
          <X />
        </button>
      </div>
      <div className="wx-tabs">
        {(Object.keys(panels) as Panel[]).map((k) => (
          <button key={k} aria-pressed={tab === k} onClick={() => select(k)}>
            {panelLabel(ui, k)}
          </button>
        ))}
      </div>
      {tab === 'brief' && (
        <>
          <div className="wx-dayline">
            <Icon />
            <strong>{title(ui, v.sky)}</strong>
            <span>{ui.date(v.at)}</span>
          </div>
          <p>
            {format(v.total - v.free)} / {format(v.total)} · {used(v).toFixed(1)}% {t('used', '已用')} ·{' '}
            {format(v.free)} {t('free', '剩余')}
          </p>
          <p>
            {v.today === null
              ? t('Today’s change needs a second reading.', '今日变化等待第二次采样。')
              : t('Free space since ', '自 ') +
                shortTime(ui, v.since!) +
                t(' today · ', ' 起可用空间变化 · ') +
                signed(ui, v.today)}
          </p>
          <p>
            {v.growth === null
              ? unavailable(ui, v)
              : t('Estimated daily growth · ', '预计每日用量增长 · ') +
                signed(ui, v.growth) +
                '  /  ' +
                t('Time to full · ', '预计耗尽 · ') +
                eta(ui, v)}
          </p>
          <Forecast ui={ui} v={v} />
          <label className="wx-threshold">
            {t('Warn if projected to fill within', '预计耗尽预警')}
            <select
              value={ui.settings.warnDays ?? 7}
              onChange={(e) => void ui.save({ warnDays: Number(e.target.value) })}
            >
              {[1, 3, 5, 7, 14, 30].map((n) => (
                <option key={n} value={n}>
                  {n + (n === 1 ? t(' day', ' 天') : t(' days', ' 天'))}
                </option>
              ))}
            </select>
          </label>
          {!v.forecast.length && v.recording && (
            <p>
              {t(
                'Forecasts require 5 observed days spanning at least 84 hours. A gap longer than 7 days restarts collection.',
                '至少观测 5 天，首尾相隔 84 小时后开始预测。单次间隔超过 7 天后重新积累。',
              )}
            </p>
          )}
          <p>
            {t(
              'The local estimate uses recent observations. A large download, cleanup or disconnected drive can change the outlook.',
              '预估基于近期本地读数。大量下载、清理或磁盘离线均可能改变趋势。',
            )}
          </p>
          <button
            className="btn primary"
            disabled={ui.busy}
            onClick={() => {
              close()
              if (!inFolder) changeRoot(v.root)
              navigate(target, { recentAfter: v.anomaly ? v.at - 48 * 3600 : null })
            }}
          >
            {advice(ui, v)}
            <ArrowUpRight />
          </button>
          <div className="wx-tools">
            {inFolder && <span>{t('Current folder', '当前文件夹')}</span>}
            {(['cleanup', 'organizer', 'migration'] as const).map((view) => (
              <button
                key={view}
                className="btn"
                disabled={ui.busy}
                onClick={() => {
                  close()
                  if (!inFolder) changeRoot(v.root)
                  ui.go(view)
                }}
              >
                {view === 'cleanup'
                  ? t('Cleanup', '安全清理')
                  : view === 'organizer'
                    ? t('Organize', '智能整理')
                    : t('Migrate', '文件迁移')}
              </button>
            ))}
            {inFolder && (
              <button
                className="btn"
                disabled={ui.busy}
                onClick={() => {
                  close()
                  changeRoot(v.root)
                }}
              >
                {t('View drive ', '查看整盘 ') + leaf(v.root)}
              </button>
            )}
          </div>
        </>
      )}
      {tab === 'all' &&
        volumes.map((d) => {
          const Mark = skies[d.sky]
          return (
            <button
              key={d.root}
              className="wx-drive"
              disabled={ui.busy}
              onClick={() => {
                close()
                changeRoot(d.root)
              }}
            >
              <Mark />
              <b>
                {leaf(d.root)} · {title(ui, d.sky)}
              </b>
              <span>
                {format(d.free)} {t('free', '可用')} · {used(d).toFixed(1)}%
              </span>
              {d.alert && <TriangleAlert className="wx-loss" />}
              <ChevronRight />
            </button>
          )
        })}
      {tab === 'past' && (
        <>
          {!v.history.length ? (
            <p>{unavailable(ui, v)}</p>
          ) : (
            <>
              <HistoryTrend ui={ui} v={v} />
              <p>
                {t('Last observation on each recorded day · free space', '每日最后一次观测 · 剩余空间')}
              </p>
              {v.history.map((d) => {
                const Mark = skies[d.sky]
                return (
                  <div key={d.date} className="wx-dayline">
                    <Mark size={19} />
                    {d.date}
                    <b>{title(ui, d.sky)}</b>
                    <span>{format(d.free)}</span>
                  </div>
                )
              })}
            </>
          )}
        </>
      )}
      {tab === 'share' && <ShareCard ui={ui} v={v} />}
    </dialog>
  )
}
export function Weather({ ui }: { ui: UI }) {
  const { t, volumes, root } = ui
  const [panel, open] = useState<Panel>()
  const v =
    volumes.find((x) => root.toLowerCase().startsWith(x.root.toLowerCase())) ||
    volumes.find((x) => x.root.toLowerCase().startsWith('c:')) ||
    volumes[0]
  if (!v)
    return (
      <div className="panel wx-unavailable">
        {t('Disk Weather · No readable local drive', '磁盘天气 · 未检测到可读的本地磁盘')}
      </div>
    )
  const Icon = skies[v.sky]
  return (
    <article
      className={
        'weather panel' +
        (ui.settings.weatherMotion === false ? ' wx-static' : '') +
        (v.alert ? ' wx-alert' : '')
      }
      aria-label={t('Disk Weather', '磁盘天气')}
    >
      <div className="wx-hero">
        <Landscape sky={v.sky} />
        <div className="wx-caption">
          <div className="wx-title">
            <Wind size={17} />
            {t('Disk Weather', '磁盘天气')}
            <button
              className="wx-drive-select"
              aria-label={t('Switch weather drive', '切换天气磁盘')}
              onClick={() => open('all')}
            >
              {leaf(v.root)} <ChevronRight size={12} />
            </button>
          </div>
          <div className="wx-state">
            <Icon size={30} strokeWidth={1.6} />
            {title(ui, v.sky)}
          </div>
          <span>
            {ui.format(v.total - v.free)} / {ui.format(v.total)} · {shortTime(ui, v.at)}
          </span>
        </div>
      </div>
      <Readings ui={ui} v={v} />
      <div className="wx-foot">
        <button className="wx-advice" onClick={() => open('brief')}>
          {v.alert ? <TriangleAlert size={16} /> : <Wind size={16} />}
          <span>
            {v.anomaly
              ? t('Weather warning · ', '气象预警 · ')
              : v.depletion_alert
                ? t('Outlook warning · ', '耗尽预警 · ')
                : v.alert
                  ? t('Usage warning · ', '用量预警 · ')
                  : ''}
            {advice(ui, v)}
          </span>
        </button>
        <div className="spacer" />
        {(Object.keys(panels) as Panel[]).map((k) => {
          const I = panels[k]
          return (
            <button
              key={k}
              title={panelLabel(ui, k)}
              aria-label={panelLabel(ui, k)}
              onClick={() => open(k)}
            >
              <I size={15} />
              {(k === 'brief' || k === 'all') && <span>{panelLabel(ui, k)}</span>}
            </button>
          )
        })}
      </div>
      {panel && <WeatherPanel tab={panel} ui={ui} v={v} close={() => open(undefined)} select={open} />}
    </article>
  )
}
