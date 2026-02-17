import { useState } from 'react'
import { X } from 'lucide-react'
import { Button } from '@/components/ui/button'
import { calDAVService, type CalDAVConfig } from '@/lib/caldav'

interface SettingsModalProps {
  open: boolean
  onOpenChange: (open: boolean) => void
  darkMode?: boolean
}

type Tab = 'general' | 'calendar' | 'notifications' | 'caldav'

export function SettingsModal({ open, onOpenChange, darkMode = false }: SettingsModalProps) {
  const [activeTab, setActiveTab] = useState<Tab>('general')
  const [caldavConfig, setCaldavConfig] = useState<CalDAVConfig>({
    url: '',
    username: '',
    password: '',
  })
  const [connecting, setConnecting] = useState(false)
  const [connectionStatus, setConnectionStatus] = useState<'idle' | 'success' | 'error'>('idle')

  const bgColor = darkMode ? 'bg-[#1A1A1E]' : 'bg-[#FFFFFF]'
  const contentBg = darkMode ? 'bg-[#111113]' : 'bg-[#FAF8F5]'
  const dividerColor = darkMode ? 'bg-[#2A2A2E]' : 'bg-[#E8E5E0]'
  const textColor = darkMode ? 'text-[#E8E6E3]' : 'text-[#1C1C1C]'
  const mutedColor = darkMode ? 'text-[#6B6B6F]' : 'text-[#6B6B6B]'
  const inputBg = darkMode ? 'bg-[#1A1A1E]' : 'bg-[#FFFFFF]'
  const placeholderColor = darkMode ? 'placeholder:text-[#6B6B6F]' : 'placeholder:text-[#9A9A9A]'
  const tabActiveBg = darkMode ? 'bg-[#222226]' : 'bg-[#F5F3F0]'

  const handleConnect = async () => {
    if (!caldavConfig.url || !caldavConfig.username || !caldavConfig.password) {
      return
    }

    setConnecting(true)
    setConnectionStatus('idle')

    try {
      const success = await calDAVService.connect(caldavConfig)
      setConnectionStatus(success ? 'success' : 'error')
    } catch {
      setConnectionStatus('error')
    } finally {
      setConnecting(false)
    }
  }

  if (!open) return null

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center">
      <div className="absolute inset-0 bg-black/30" onClick={() => onOpenChange(false)} />
      <div
        className={`relative ${bgColor} rounded-2xl w-[600px] max-h-[80vh] overflow-hidden shadow-xl`}
        style={{ boxShadow: '0 8px 24px rgba(0,0,0,0.15)' }}
      >
        {/* Header */}
        <div className="flex items-center justify-between p-7">
          <span className={`text-xl font-semibold ${textColor}`}>Settings</span>
          <Button
            variant="ghost"
            size="icon"
            className={`h-8 w-8 rounded-lg ${darkMode ? 'hover:bg-[#222226]' : 'hover:bg-[#F5F3F0]'}`}
            onClick={() => onOpenChange(false)}
          >
            <X className={`h-4 w-4 ${mutedColor}`} />
          </Button>
        </div>

        <div className={`h-px ${dividerColor}`} />

        {/* Navigation Tabs */}
        <div className="flex gap-1 px-7 py-4">
          {(['general', 'calendar', 'notifications', 'caldav'] as Tab[]).map((tab) => (
            <button
              key={tab}
              onClick={() => setActiveTab(tab)}
              className={`px-3 py-2 rounded-lg text-[13px] font-medium transition-colors ${
                activeTab === tab
                  ? `${tabActiveBg} ${textColor}`
                  : `${mutedColor} hover:${textColor}`
              }`}
            >
              {tab.charAt(0).toUpperCase() + tab.slice(1)}
            </button>
          ))}
        </div>

        {/* Content */}
        <div className={`p-5 ${contentBg} rounded-xl mx-5 mb-5`}>
          {activeTab === 'general' && (
            <div className="flex flex-col gap-5">
              <div className="flex items-center justify-between">
                <div className="flex flex-col gap-1">
                  <span className={`text-sm font-medium ${textColor}`}>Week starts on</span>
                  <span className={`text-xs ${mutedColor}`}>Choose the first day of the week</span>
                </div>
                <button
                  className={`px-3 py-2 rounded-lg ${inputBg} text-sm ${textColor}`}
                >
                  Monday
                </button>
              </div>
              <div className="flex items-center justify-between">
                <div className="flex flex-col gap-1">
                  <span className={`text-sm font-medium ${textColor}`}>Time zone</span>
                  <span className={`text-xs ${mutedColor}`}>Set your local time zone</span>
                </div>
                <button
                  className={`px-3 py-2 rounded-lg ${inputBg} text-sm ${textColor}`}
                >
                  UTC-8
                </button>
              </div>
              <div className="flex items-center justify-between">
                <div className="flex flex-col gap-1">
                  <span className={`text-sm font-medium ${textColor}`}>Default view</span>
                  <span className={`text-xs ${mutedColor}`}>Opening calendar view</span>
                </div>
                <button
                  className={`px-3 py-2 rounded-lg ${inputBg} text-sm ${textColor}`}
                >
                  Month
                </button>
              </div>
            </div>
          )}

          {activeTab === 'caldav' && (
            <div className="flex flex-col gap-4">
              <div className="flex flex-col gap-1.5">
                <label className={`text-[13px] font-medium ${textColor}`}>Server URL</label>
                <input
                  type="url"
                  value={caldavConfig.url}
                  onChange={(e) => setCaldavConfig({ ...caldavConfig, url: e.target.value })}
                  placeholder="https://caldav.example.com"
                  className={`w-full px-3 py-2.5 rounded-lg ${inputBg} text-sm ${textColor} ${placeholderColor} outline-none border-none focus:ring-2 focus:ring-[#1E3A5F]`}
                />
              </div>
              <div className="flex flex-col gap-1.5">
                <label className={`text-[13px] font-medium ${textColor}`}>Username</label>
                <input
                  type="text"
                  value={caldavConfig.username}
                  onChange={(e) => setCaldavConfig({ ...caldavConfig, username: e.target.value })}
                  placeholder="Enter username"
                  className={`w-full px-3 py-2.5 rounded-lg ${inputBg} text-sm ${textColor} ${placeholderColor} outline-none border-none focus:ring-2 focus:ring-[#1E3A5F]`}
                />
              </div>
              <div className="flex flex-col gap-1.5">
                <label className={`text-[13px] font-medium ${textColor}`}>Password</label>
                <input
                  type="password"
                  value={caldavConfig.password}
                  onChange={(e) => setCaldavConfig({ ...caldavConfig, password: e.target.value })}
                  placeholder="••••••••"
                  className={`w-full px-3 py-2.5 rounded-lg ${inputBg} text-sm ${textColor} ${placeholderColor} outline-none border-none focus:ring-2 focus:ring-[#1E3A5F]`}
                />
              </div>

              {connectionStatus === 'success' && (
                <div className="text-sm text-green-500">Connected successfully!</div>
              )}
              {connectionStatus === 'error' && (
                <div className="text-sm text-red-500">Failed to connect. Please check your credentials.</div>
              )}

              <Button
                onClick={handleConnect}
                disabled={connecting || !caldavConfig.url || !caldavConfig.username || !caldavConfig.password}
                className="bg-[#1E3A5F] text-white mt-2"
              >
                {connecting ? 'Connecting...' : 'Connect'}
              </Button>
            </div>
          )}

          {activeTab === 'calendar' && (
            <div className={`text-sm ${mutedColor}`}>Calendar settings coming soon...</div>
          )}

          {activeTab === 'notifications' && (
            <div className={`text-sm ${mutedColor}`}>Notification settings coming soon...</div>
          )}
        </div>

        {/* Footer */}
        <div className="flex justify-end gap-3 px-7 pb-7">
          <Button
            variant="outline"
            onClick={() => onOpenChange(false)}
            className={darkMode ? 'bg-[#222226] text-[#E8E6E3] border-none' : 'bg-[#F5F3F0]'}
          >
            Cancel
          </Button>
          <Button
            onClick={() => onOpenChange(false)}
            className="bg-[#1E3A5F] text-white"
          >
            Save Changes
          </Button>
        </div>
      </div>
    </div>
  )
}
