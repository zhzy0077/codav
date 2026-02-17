import { useState, useEffect } from 'react'
import { CalendarDesktop } from '@/components/CalendarDesktop'
import { CalendarMobile } from '@/components/CalendarMobile'

function App() {
  const [darkMode, setDarkMode] = useState(false)
  const [isMobile, setIsMobile] = useState(false)

  useEffect(() => {
    const checkMobile = () => {
      setIsMobile(window.innerWidth < 1024)
    }

    checkMobile()
    window.addEventListener('resize', checkMobile)

    // Check system preference for dark mode
    const prefersDark = window.matchMedia('(prefers-color-scheme: dark)').matches
    setDarkMode(prefersDark)

    return () => window.removeEventListener('resize', checkMobile)
  }, [])

  // Toggle theme
  const toggleTheme = () => {
    setDarkMode(!darkMode)
  }

  return (
    <div className={darkMode ? 'dark' : ''}>
      {/* Theme Toggle Button - Fixed position */}
      <button
        onClick={toggleTheme}
        className="fixed top-4 right-4 z-50 px-4 py-2 rounded-lg bg-gray-200 dark:bg-gray-800 text-sm font-medium hover:bg-gray-300 dark:hover:bg-gray-700 transition-colors"
      >
        {darkMode ? '☀️ Light' : '🌙 Dark'}
      </button>

      {isMobile ? (
        <CalendarMobile darkMode={darkMode} />
      ) : (
        <CalendarDesktop darkMode={darkMode} />
      )}
    </div>
  )
}

export default App
