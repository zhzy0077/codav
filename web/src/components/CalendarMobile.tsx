import { ChevronLeft, ChevronRight } from 'lucide-react'
import { Button } from '@/components/ui/button'

// Mobile weekdays
const weekdays = ['M', 'T', 'W', 'T', 'F', 'S', 'S']

// Generate calendar grid for February 2026 (mobile view)
const generateCalendarDays = () => {
  const days: { day: number; isCurrentMonth: boolean; isToday: boolean }[] = []

  // Previous month days to fill the first week
  for (let i = 26; i <= 31; i++) {
    days.push({ day: i, isCurrentMonth: false, isToday: false })
  }

  // Current month days (February 2026 has 28 days)
  for (let i = 1; i <= 28; i++) {
    days.push({ day: i, isCurrentMonth: true, isToday: i === 17 })
  }

  // Next month days to fill the grid (only need 1 more week)
  for (let i = 1; i <= 7; i++) {
    days.push({ day: i, isCurrentMonth: false, isToday: false })
  }

  return days
}

const calendarDays = generateCalendarDays()

// Events data (same as desktop)
const events = [
  { title: 'Team Standup', time: '09:00 – 10:30', color: '#1E3A5F' },
  { title: 'Design Review', time: '11:00 – 12:00', color: '#3D6B4F' },
  { title: 'Sprint Planning', time: '14:30 – 15:30', color: '#8B4049' },
]

interface CalendarMobileProps {
  darkMode?: boolean
}

export function CalendarMobile({ darkMode = false }: CalendarMobileProps) {
  const bgColor = darkMode ? 'bg-[#111113]' : 'bg-[#FAF8F5]'
  const surfaceColor = darkMode ? 'bg-[#1A1A1E]' : 'bg-[#FFFFFF]'
  const dividerColor = darkMode ? 'bg-[#2A2A2E]' : 'bg-[#E8E5E0]'
  const textColor = darkMode ? 'text-[#FFFFFF]' : 'text-[#1C1C1C]'
  const mutedColor = darkMode ? 'text-[#6B6B6F]' : 'text-[#9A9A9A]'
  const cellBg = darkMode ? 'bg-[#1A1A1E]' : 'bg-[#EFEDEA]'

  const chunkedDays = []
  for (let i = 0; i < calendarDays.length; i += 7) {
    chunkedDays.push(calendarDays.slice(i, i + 7))
  }

  return (
    <div className={`min-h-screen ${bgColor} flex flex-col`}>
      {/* Header */}
      <div className={`flex items-center justify-between px-7 py-6 pb-3`}>
        <div className="flex flex-col gap-0.5">
          <span className={`text-[22px] font-semibold ${textColor} tracking-tight`}>
            February 2026
          </span>
        </div>
        <div className="flex items-center gap-2">
          <Button variant="ghost" size="icon" className={`${cellBg} rounded-full h-8 w-8`}>
            <ChevronLeft className={`h-4 w-4 ${textColor}`} />
          </Button>
          <Button variant="ghost" size="icon" className={`${cellBg} rounded-full h-8 w-8`}>
            <ChevronRight className={`h-4 w-4 ${textColor}`} />
          </Button>
        </div>
      </div>

      {/* Weekdays */}
      <div className={`flex gap-1 px-7 py-2`}>
        {weekdays.map((day, index) => (
          <div
            key={index}
            className={`flex-1 text-center text-xs font-medium ${mutedColor}`}
          >
            {day}
          </div>
        ))}
      </div>

      {/* Calendar Grid */}
      <div className="flex flex-col gap-0.5 px-6 py-1">
        {chunkedDays.map((week, weekIndex) => (
          <div key={weekIndex} className="flex gap-0.5">
            {week.map((day, dayIndex) => {
              const isSelected = day.isToday
              return (
                <div
                  key={dayIndex}
                  className={`flex-1 h-11 rounded-lg flex items-center justify-center ${
                    !day.isCurrentMonth
                      ? cellBg
                      : isSelected
                      ? darkMode
                        ? 'bg-[#1E3A5F]'
                        : 'bg-[#1E3A5F]'
                      : surfaceColor
                  }`}
                >
                  <span
                    className={`text-sm ${
                      !day.isCurrentMonth
                        ? mutedColor
                        : isSelected
                        ? 'text-white'
                        : textColor
                    }`}
                  >
                    {day.day}
                  </span>
                </div>
              )
            })}
          </div>
        ))}
      </div>

      {/* Divider */}
      <div className={`h-px ${dividerColor} mx-7 my-4`} />

      {/* Today Section */}
      <div className="flex flex-col flex-1 px-7 pb-6">
        {/* Today Row */}
        <div className="flex items-center justify-between mb-4">
          <span className={`text-[17px] font-medium ${textColor} tracking-tight`}>
            Today, Feb 17
          </span>
          <span className="bg-[#1E3A5F]/10 text-[#1E3A5F] text-xs font-medium px-2.5 py-1 rounded-lg">
            3 events
          </span>
        </div>

        {/* Events List */}
        <div className="flex flex-col gap-2">
          {events.map((event, index) => (
            <div
              key={index}
              className={`flex items-center gap-3 rounded-2xl p-3.5 ${surfaceColor}`}
            >
              <div
                className="w-0.5 h-8 rounded"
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
      </div>
    </div>
  )
}
