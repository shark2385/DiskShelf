import { createRoot } from 'react-dom/client'
import './style.css'
import { useDesktop } from './state'
import { Shell } from './Shell'
import { Overview } from './Overview'
import { Browser } from './Browser'
import { Utilities } from './Utilities'
import { Plans } from './Plans'
function App() {
  const ui = useDesktop()
  const Screen =
    ui.view === 'overview'
      ? Overview
      : ['history', 'apps', 'tasks', 'settings'].includes(ui.view)
        ? Utilities
        : ['organizer', 'migration', 'cleanup', 'recovery', 'duplicates'].includes(ui.view)
          ? Plans
          : Browser
  return (
    <Shell ui={ui}>
      <Screen key={ui.view + ui.root} ui={ui} />
    </Shell>
  )
}
createRoot(document.getElementById('root')!).render(<App />)
