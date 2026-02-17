export interface CalDAVConfig {
  url: string
  username: string
  password: string
}

export interface Calendar {
  id: string
  name: string
  description?: string
  color?: string
}

export interface CalendarEvent {
  uid: string
  summary: string
  description?: string
  start: Date
  end: Date
  location?: string
  calendar?: string
}

class CalDAVService {
  private calendars: Calendar[] = []
  private events: CalendarEvent[] = []
  private connected = false

  async connect(config: CalDAVConfig): Promise<boolean> {
    try {
      const response = await fetch(config.url, {
        method: 'PROPFIND',
        headers: {
          'Authorization': `Basic ${btoa(`${config.username}:${config.password}`)}`,
          'Content-Type': 'application/xml',
          'Depth': '1',
        },
        body: `<?xml version="1.0" encoding="UTF-8"?>
<d:propfind xmlns:d="DAV:" xmlns:cs="http://calendarserver.org/ns/">
  <d:prop>
    <d:displayname />
    <cs:calendar-description />
    <cs:calendar-color />
  </d:prop>
</d:propfind>`,
      })

      if (response.ok || response.status === 207) {
        this.connected = true
        return true
      }
      return false
    } catch (error) {
      console.error('Failed to connect to CalDAV server:', error)
      return false
    }
  }

  async fetchCalendars(config: CalDAVConfig): Promise<Calendar[]> {
    try {
      const response = await fetch(config.url, {
        method: 'PROPFIND',
        headers: {
          'Authorization': `Basic ${btoa(`${config.username}:${config.password}`)}`,
          'Content-Type': 'application/xml',
          'Depth': '1',
        },
        body: `<?xml version="1.0" encoding="UTF-8"?>
<d:propfind xmlns:d="DAV:" xmlns:cs="http://calendarserver.org/ns/">
  <d:prop>
    <d:displayname />
    <cs:calendar-description />
  </d:prop>
</d:propfind>`,
      })

      if (response.ok || response.status === 207) {
        const text = await response.text()
        const parser = new DOMParser()
        const doc = parser.parseFromString(text, 'text/xml')
        const responses = doc.querySelectorAll('response')

        this.calendars = Array.from(responses).map((resp) => {
          const href = resp.querySelector('href')?.textContent || ''
          const displayName = resp.querySelector('displayname')?.textContent || 'Unnamed Calendar'
          return {
            id: href,
            name: displayName,
          }
        })

        return this.calendars
      }
      return []
    } catch (error) {
      console.error('Failed to fetch calendars:', error)
      return []
    }
  }

  async fetchEvents(config: CalDAVConfig, calendarUrl?: string): Promise<CalendarEvent[]> {
    const targetUrl = calendarUrl || config.url

    try {
      const startOfMonth = new Date()
      startOfMonth.setDate(1)
      startOfMonth.setHours(0, 0, 0, 0)

      const endOfMonth = new Date()
      endOfMonth.setMonth(endOfMonth.getMonth() + 1, 0)
      endOfMonth.setHours(23, 59, 59, 999)

      const response = await fetch(targetUrl, {
        method: 'REPORT',
        headers: {
          'Authorization': `Basic ${btoa(`${config.username}:${config.password}`)}`,
          'Content-Type': 'application/xml',
          'Depth': '1',
        },
        body: `<?xml version="1.0" encoding="UTF-8"?>
<c:calendar-query xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav">
  <d:prop>
    <d:getetag />
    <c:calendar-data />
  </d:prop>
  <c:filter>
    <c:comp-filter name="VCALENDAR">
      <c:comp-filter name="VEVENT">
        <c:time-range start="${startOfMonth.toISOString().replace(/[-:]/g, '').split('.')[0]}Z" end="${endOfMonth.toISOString().replace(/[-:]/g, '').split('.')[0]}Z" />
      </c:comp-filter>
    </c:comp-filter>
  </c:filter>
</c:calendar-query>`,
      })

      if (response.ok || response.status === 207) {
        const text = await response.text()
        const events = this.parseiCalendar(text)
        return events
      }
      return []
    } catch (error) {
      console.error('Failed to fetch events:', error)
      return []
    }
  }

  private parseiCalendar(icalData: string): CalendarEvent[] {
    const events: CalendarEvent[] = []
    const lines = icalData.split(/\r?\n/)
    let currentEvent: Partial<CalendarEvent> = {}
    let inEvent = false

    for (const line of lines) {
      if (line.startsWith('BEGIN:VEVENT')) {
        inEvent = true
        currentEvent = {}
      } else if (line.startsWith('END:VEVENT')) {
        if (currentEvent.uid && currentEvent.summary && currentEvent.start && currentEvent.end) {
          events.push(currentEvent as CalendarEvent)
        }
        inEvent = false
      } else if (inEvent) {
        if (line.startsWith('UID:')) {
          currentEvent.uid = line.substring(4)
        } else if (line.startsWith('SUMMARY:')) {
          currentEvent.summary = line.substring(8)
        } else if (line.startsWith('DESCRIPTION:')) {
          currentEvent.description = line.substring(12)
        } else if (line.startsWith('LOCATION:')) {
          currentEvent.location = line.substring(9)
        } else if (line.startsWith('DTSTART')) {
          const match = line.match(/DTSTART(?::|;VALUE=DATE:)(\d{8}(?:T\d{6})?)/)
          if (match) {
            currentEvent.start = this.parseiCalDate(match[1])
          }
        } else if (line.startsWith('DTEND')) {
          const match = line.match(/DTEND(?::|VALUE=DATE:)(\d{8}(?:T\d{6})?)/)
          if (match) {
            currentEvent.end = this.parseiCalDate(match[1])
          }
        }
      }
    }

    return events
  }

  private parseiCalDate(dateStr: string): Date {
    if (dateStr.length === 8) {
      const year = parseInt(dateStr.substring(0, 4))
      const month = parseInt(dateStr.substring(4, 6)) - 1
      const day = parseInt(dateStr.substring(6, 8))
      return new Date(year, month, day)
    } else if (dateStr.length === 15) {
      const year = parseInt(dateStr.substring(0, 4))
      const month = parseInt(dateStr.substring(4, 6)) - 1
      const day = parseInt(dateStr.substring(6, 8))
      const hour = parseInt(dateStr.substring(9, 11))
      const minute = parseInt(dateStr.substring(11, 13))
      const second = parseInt(dateStr.substring(13, 15))
      return new Date(Date.UTC(year, month, day, hour, minute, second))
    }
    return new Date()
  }

  getCalendars(): Calendar[] {
    return this.calendars
  }

  getEvents(): CalendarEvent[] {
    return this.events
  }

  isConnected(): boolean {
    return this.connected
  }

  disconnect(): void {
    this.connected = false
    this.calendars = []
    this.events = []
  }
}

export const calDAVService = new CalDAVService()
