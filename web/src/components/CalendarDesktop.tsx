import { useState } from 'react'
import { ChevronLeft, ChevronRight, Settings } from 'lucide-react'
import { Button } from '@/components/ui/button'
import { Avatar, AvatarFallback } from '@/components/ui/avatar'
import { SettingsModal } from './SettingsModal'

// Calendar data
const weekdays = ['MON', 'TUE', 'WED', 'THU', 'FRI', 'SAT', 'SUN']

// Calendar grid data with event indicators
const calendarData = [
  // Week 1 (Jan 26 - Feb 1)
  [
    { day: 26, isCurrentMonth: false, events: [] },
    { day: 27, isCurrentMonth: false, events: [] },
    { day: 28, isCurrentMonth: false, events: [] },
    { day: 29, isCurrentMonth: false, events: [] },
    { day: 30, isCurrentMonth: false, events: [] },
    { day: 31, isCurrentMonth: false, events: [] },
    { day: 1, isCurrentMonth: true, events: [] },
  ],
  // Week 2 (Feb 2-8)
  [
    { day: 2, isCurrentMonth: true, events: [] },
    { day: 3, isCurrentMonth: true, events: [] },
    { day: 4, isCurrentMonth: true, events: [] },
    { day: 5, isCurrentMonth: true, events: ['#3D6B4F'] },
    { day: 6, isCurrentMonth: true, events: [] },
    { day: 7, isCurrentMonth: true, events: [] },
    { day: 8, isCurrentMonth: true, events: [] },
  ],
  // Week 3 (Feb 9-15)
  [
    { day: 9, isCurrentMonth: true, events: [] },
    { day: 10, isCurrentMonth: true, events: ['#1E3A5F'] },
    { day: 11, isCurrentMonth: true, events: ['#3D6B4F'] },
    { day: 12, isCurrentMonth: true, events: [] },
    { day: 13, isCurrentMonth: true, events: ['#8B4049'] },
    { day: 14, isCurrentMonth: true, events: [] },
    { day: 15, isCurrentMonth: true, events: [] },
  ],
  // Week 4 (Feb 16-22) - contains today
  [
    { day: 16, isCurrentMonth: true, events: [] },
    { day: 17, isCurrentMonth: true, events: ['#1E3A5F'], isToday: true },
    { day: 18, isCurrentMonth: true, events: ['#1E3A5F'] },
    { day: 19, isCurrentMonth: true, events: [] },
    { day: 20, isCurrentMonth: true, events: ['#3D6B4F', '#1E3A5F'] },
    { day: 21, isCurrentMonth: true, events: [] },
    { day: 22, isCurrentMonth: true, events: [] },
  ],
  // Week 5 (Feb 23 - Mar 1)
  [
    { day: 23, isCurrentMonth: true, events: [] },
    { day: 24, isCurrentMonth: true, events: [] },
    { day: 25, isCurrentMonth: true, events: ['#1E3A5F'] },
    { day: 26, isCurrentMonth: true, events: [] },
    { day: 27, isCurrentMonth: true, events: [] },
    { day: 28, isCurrentMonth: true, events: [] },
    { day: 1, isCurrentMonth: false, events: [] },
  ],
]

// Events data for sidebar
const events = [
  { title: 'Team Standup', time: '09:00 – 10:30 · Room 4B', color: '#1E3A5F' },
  { title: 'Design Review', time: '11:00 – 12:00 · Virtual', color: '#3D6B4F' },
  { title: 'Sprint Planning', time: '14:30 – 15:30 · Main Hall', color: '#8B4049' },
]

// Reminders data
const reminders = [
  { text: 'Prepare Q1 report slides', completed: false },
  { text: 'Send meeting agenda', completed: true },
  { text: 'Review PR #342', completed: false },
]

interface CalendarDesktopProps {
  darkMode?: boolean
}

export function CalendarDesktop({ darkMode = false }: CalendarDesktopProps) {
  const [settingsOpen, setSettingsOpen] = useState(false)
  const bgColor = darkMode ? 'bg-[#111113]' : 'bg-[#FAF8F5]'
  const surfaceColor = darkMode ? 'bg-[#1A1A1E]' : 'bg-[#FFFFFF]'
  const dividerColor = darkMode ? 'bg-[#2A2A2E]' : 'bg-[#E8E5E0]'
  const textColor = darkMode ? 'text-[#FFFFFF]' : 'text-[#1C1C1C]'
  const mutedColor = darkMode ? 'text-[#6B6B6F]' : 'text-[#9A9A9A]'
  const cardBg = darkMode ? 'bg-[#111113]' : 'bg-[#FAF8F5]'
  const btnBg = darkMode ? 'bg-[#2A2A2E]' : 'bg-[#F5F3F0]'
  const tileBg = darkMode ? 'bg-[#1A1A1E]' : 'bg-[#F8F7F5]'
  const tileBgOutside = darkMode ? 'bg-[#1A1A1E]' : 'bg-[#EFEDEA]'
  const tileTextOutside = darkMode ? 'text-[#6B6B6F]' : 'text-[#B8B4AE]'

  return (
    <div className={`min-h-screen ${bgColor} flex flex-col`}>
      {/* Top Bar */}
      <div className={`flex items-center justify-between ${surfaceColor} px-10 py-4`}>
        <div className="flex items-center gap-2">
          <div className="w-2.5 h-2.5 rounded-full bg-[#1E3A5F]" />
          <span className={`text-base font-semibold ${textColor} tracking-tight`}>Calendar</span>
        </div>
        <div className="flex items-center gap-3">
          <Button
            variant="ghost"
            size="icon"
            className={`${btnBg} rounded-full h-9 w-9`}
            onClick={() => setSettingsOpen(true)}
          >
            <Settings className={`h-4 w-4 ${textColor}`} />
          </Button>
          <Button variant="ghost" size="icon" className={`${btnBg} rounded-full h-9 w-9`}>
            <ChevronLeft className={`h-4 w-4 ${textColor}`} />
          </Button>
          <span className={`text-sm font-medium ${textColor} min-w-[120px] text-center`}>February 2026</span>
          <Button variant="ghost" size="icon" className={`${btnBg} rounded-full h-9 w-9`}>
            <ChevronRight className={`h-4 w-4 ${textColor}`} />
          </Button>
          <Button
            className="bg-[#1E3A5F] text-white rounded-full px-5 h-9"
            size="sm"
          >
            Today
          </Button>
          <Avatar className="h-9 w-9 ml-2">
            <AvatarFallback className={`${btnBg} ${textColor} text-xs`}>JD</AvatarFallback>
          </Avatar>
        </div>
      </div>

      {/* Divider */}
      <div className={`h-px ${dividerColor}`} />

      {/* Body */}
      <div className="flex flex-1">
        {/* Calendar Panel */}
        <div className="flex-1 p-8">
          {/* Weekday Headers */}
          <div className="flex gap-1 mb-5 px-1">
            {weekdays.map((day) => (
              <div
                key={day}
                className={`flex-1 text-center text-[11px] font-medium tracking-wide ${mutedColor}`}
              >
                {day}
              </div>
            ))}
          </div>

          {/* Calendar Grid */}
          <div className="flex flex-col gap-1 h-full">
            {calendarData.map((week, weekIndex) => (
              <div key={weekIndex} className="flex gap-1 flex-1">
                {week.map((day, dayIndex) => (
                  <div
                    key={dayIndex}
                    className={`flex-1 rounded-lg p-2 flex flex-col items-center justify-start gap-1 ${
                      day.isCurrentMonth ? tileBg : tileBgOutside
                    }`}
                  >
                    <span
                      className={`text-[13px] font-medium ${
                        !day.isCurrentMonth
                          ? tileTextOutside
                          : day.isToday
                          ? 'text-[#1E3A5F] font-semibold'
                          : textColor
                      }`}
                    >
                      {day.day}
                    </span>
                    {/* Today indicator dot */}
                    {day.isToday && (
                      <div className="w-1.5 h-1.5 rounded-full bg-[#1E3A5F]" />
                    )}
                    {/* Event indicators */}
                    {day.events.length > 0 && !day.isToday && (
                      <div className="flex gap-0.5 w-full px-1">
                        {day.events.slice(0, 2).map((color, i) => (
                          <div
                            key={i}
                            className="h-1 flex-1 rounded-[3px]"
                            style={{ backgroundColor: color }}
                          />
                        ))}
                      </div>
                    )}
                  </div>
                ))}
              </div>
            ))}
          </div>
        </div>

        {/* Sidebar */}
        <div className={`w-[380px] ${surfaceColor} p-8 flex flex-col gap-7`}>
          {/* Today's Header */}
          <div className="flex flex-col gap-1.5">
            <span className={`text-[22px] font-medium ${textColor} tracking-tight`}>
              Tuesday, Feb 17
            </span>
            <span className={`text-sm ${mutedColor}`}>3 events today</span>
          </div>

          <div className={`h-px ${dividerColor}`} />

          {/* Schedule Section */}
          <div>
            <span className={`text-[11px] font-medium tracking-wider ${mutedColor}`}>
              SCHEDULE
            </span>
          </div>

          {/* Events */}
          <div className="flex flex-col gap-2.5 flex-1">
            {events.map((event, index) => (
              <div
                key={index}
                className={`flex items-center gap-3.5 rounded-xl p-4 ${cardBg}`}
              >
                <div
                  className="w-0.5 h-9 rounded"
                  style={{ backgroundColor: event.color }}
                />
                <div className="flex flex-col gap-0.5">
                  <span className={`text-sm font-medium ${textColor}`}>
                    {event.title}
                  </span>
                  <span className={`text-xs ${mutedColor}`}>{event.time}</span>
                </div>
              </div>
            ))}
          </div>

          <div className={`h-px ${dividerColor}`} />

          {/* Reminders Section */}
          <div>
            <span className={`text-[11px] font-medium tracking-wider ${mutedColor}`}>
              REMINDERS
            </span>
          </div>

          {/* Reminders List */}
          <div className="flex flex-col gap-2.5">
            {reminders.map((reminder, index) => (
              <div key={index} className="flex items-center gap-2.5">
                <div
                  className={`w-4.5 h-4.5 rounded-md border-2 flex items-center justify-center ${
                    reminder.completed
                      ? 'bg-[#1E3A5F] border-[#1E3A5F]'
                      : 'border-[#9A9A9A]'
                  }`}
                >
                  {reminder.completed && (
                    <svg
                      className="w-3 h-3 text-white"
                      fill="none"
                      viewBox="0 0 24 24"
                      stroke="currentColor"
                    >
                      <path
                        strokeLinecap="round"
                        strokeLinejoin="round"
                        strokeWidth={3}
                        d="M5 13l4 4L19 7"
                      />
                    </svg>
                  )}
                </div>
                <span
                  className={`text-[13px] ${
                    reminder.completed ? mutedColor : textColor
                  }`}
                >
                  {reminder.text}
                </span>
              </div>
            ))}
          </div>
        </div>
      </div>

      <SettingsModal open={settingsOpen} onOpenChange={setSettingsOpen} darkMode={darkMode} />
    </div>
  )
}
