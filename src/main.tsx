import { lazy, Suspense } from 'react'
import { createRoot } from 'react-dom/client'
import { FloatWindow } from './FloatWindow'
import { QuickWindow } from './QuickWindow'
import './style.css'

const MainWindow = lazy(() => import('./MainWindow'))

function App() {
  if (location.hash === '#float') return <FloatWindow />
  if (location.hash === '#quick') return <QuickWindow />
  return <Suspense><MainWindow /></Suspense>
}

createRoot(document.getElementById('root')!).render(<App />)
