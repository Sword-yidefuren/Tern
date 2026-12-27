export type CampusArticle = {
  title: string
  department: string
  summary: string
  url: string
  is_new: boolean | null
}
const reasons = {
  network: '连接学校网站失败，请检查校园网连接',
  access: '校园网站要求登录或拒绝访问',
  page: '未收到预期的公文通页面',
  parse: '未能识别通知列表，无法确认新增',
  detail: '通知详情获取不完整，无法确认新增',
  history: '采集记录不可用，无法判断新增',
  storage: '日报保存失败，请检查目录和磁盘空间',
}
export type CampusReport = {
  date: string
  articles: CampusArticle[]
  collection?: { checked_at: string; matched: number; new_count: number } | null
  issue?: { date: string; checked_at: string; reason: keyof typeof reasons } | null
}
function warning(report: CampusReport) {
  const issue = report.issue
  if (issue) return issue.checked_at.slice(0, 5) + ' · ' + reasons[issue.reason]
  return report.articles.length ? '' : '日报为空，无法确认新增'
}
export type CampusIndex = { folder: string | null; dates: string[]; error: string | null }
export type CampusSource = {
  index(): Promise<CampusIndex>
  read(date: string): Promise<CampusReport>
  pick(): Promise<boolean>
  disconnect(): Promise<void>
}

// Filenames use the PC's local calendar, not UTC (especially important before 08:00).
export function localDay(date: Date) {
  const pad = (n: number) => String(n).padStart(2, '0')
  return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}`
}
export function dayLabel(day: string) {
  const [year, month, date] = day.split('-')
  return `${+year === new Date().getFullYear() ? '' : year + ' 年 '}${+month} 月 ${+date} 日`
}
export function additions(report: CampusReport) {
  if (!report.articles.length || report.articles.some((a) => typeof a.is_new !== 'boolean')) return null
  return report.articles.filter((a) => a.is_new)
}
// Exclude only explicit topics. A department or an old category alone is never enough.
const shared = /师生|本科|全体学生|全校学生|全校同学|全校开放|面向全校|本硕|校招|就业|招聘|实习|实训|志愿者|招募|开放预约|校园网|停电|停水/
const studentContext = /学生|同学|研究生|硕士生|博士生|毕业|应届|在校生|新生|学分|选课|学籍|教务系统|助学|奖学|大创/
const staffOnly = /仅(?:限|面向|供)(?:本校|全校|我校|在职|在岗|在编|专任)*(?:教职工|教师|教工|科研人员)/
const staffBusiness = /(?:教职工|教工|教师|教职员工)(?:年度|岗位|专业技术|个人)?(?:职称|绩效|体检|疗休养|工资|薪酬|聘任|聘用|考核|评优|培训|研修|福利|住房公积金)|职称(?:评审|申报|认定)|专业技术职务(?:评审|聘任)/
const funding = /自然科学基金|社会科学基金|社科基金|科研基金|科研项目|科技计划项目|科研课题|哲学社会科学规划项目|重点研发计划|重点专项|科技重大专项/
const grantBusiness = /申报|立项|获批|获资助|获得|获.{0,15}资助|批准|拨付|到账|经费|结题|验收|限项|指南|评审|公示|预算/
const graduateOnly = /(?:研究生|硕士生|博士生)(?:国家|学业|新生)?(?:奖学金|助学金|中期考核|导师遴选|导师资格)|仅限(?:在读)?(?:研究生|硕士生|博士生)/

function shouldCollapse(item: CampusArticle) {
  const title = item.title.replace(/\s/g, '')
  const text = title + '。' + item.summary.replace(/\s/g, '')
  if (shared.test(text)) return false
  if (graduateOnly.test(title)) return true
  if (studentContext.test(text)) return false
  return (
    staffOnly.test(title) ||
    staffBusiness.test(title) ||
    /科研经费|科研项目经费|(?:教师|教授|团队).{0,20}获.{0,16}(?:经费|基金资助|科研资助)/.test(title) ||
    (funding.test(title) && grantBusiness.test(title))
  )
}

// This is a view of today's additions. Never filter the archive or change the reported count.
export function campusHome(report: CampusReport | null) {
  const fresh = report ? additions(report) ?? [] : []
  const visible = fresh.filter(item => !shouldCollapse(item))
  return { fresh, visible, collapsed: fresh.length - visible.length }
}

export function reportLabel(report: CampusReport) {
  const fresh = additions(report)
  if (warning(report)) return warning(report)
  if (report.collection && fresh?.length === 0) return '已检查 ' + report.articles.length + ' 条，确认无新增'
  if (fresh === null) return '新增数量未知'
  return fresh.length ? `新增 ${fresh.length} 条` : '日报标记无新增'
}
function message(error: unknown) {
  return typeof error === 'string' ? error : '暂时无法读取日报，请重试'
}

// One folder at a time. Keep only the current and browsed issue in memory.
// Polling the homepage must never replace the historical issue the user is reading.
export class CampusStore {
  source: CampusSource
  folder: string | null = null
  today = ''
  dates: string[] = []
  current: CampusReport | null = null
  history: CampusReport | null = null
  selected = ''
  failure = ''
  historyError = ''
  actionError = ''
  busy = false
  choosing = false
  checked = ''
  constructor(source: CampusSource) {
    this.source = source
  }
  get report() {
    return this.selected ? this.history : this.current
  }
  get date() {
    return this.selected || this.today
  }
  get error() {
    return this.actionError || (this.selected ? this.historyError : this.failure)
  }
  get received() {
    return this.current?.date === this.today && !this.failure
  }
  get status() {
    if (this.error) return this.error
    if (!this.folder) return this.busy ? '正在检查日报目录…' : '尚未选择日报文件夹'
    if (this.selected) return ''
    if (this.received && this.current)
      return `${dayLabel(this.today)} · 已收到 · ${reportLabel(this.current)}`
    return '尚未收到今日日报'
  }
  get timing() {
    return this.checked
      ? `${this.checked} 检查 · ${this.checked > '08:30' ? '已过通常生成时间' : '通常 08:30 生成'}`
      : ''
  }
  followToday() {
    this.selected = ''
    this.history = null
    this.historyError = ''
  }
  clear() {
    this.followToday()
    this.current = null
    this.folder = null
    this.dates = []
    this.checked = this.failure = this.actionError = ''
  }
  async configure(remove = false) {
    if (this.busy || this.choosing) return
    this.choosing = true
    this.actionError = ''
    try {
      if (remove) await this.source.disconnect()
      else if (!(await this.source.pick())) return
      this.clear()
    } catch (err) {
      this.actionError = message(err)
      return
    } finally {
      this.choosing = false
    }
    await this.refresh()
  }
  async select(date: string) {
    if (this.busy || this.choosing) return
    if (date === this.today) {
      this.followToday()
      return this.refresh()
    }
    this.history = this.report
    this.selected = date
    this.historyError = this.actionError = ''
    this.busy = true
    try {
      const report = await this.source.read(date)
      if (this.selected === date) {
        this.historyError = warning(report)
        if (report.articles.length || !this.history) this.history = report
      }
    } catch (e) {
      if (this.selected === date) this.historyError = message(e)
    } finally {
      this.busy = false
    }
  }
  async refresh(at = new Date()) {
    if (this.busy || this.choosing) return
    this.busy = true
    this.today = localDay(at)
    this.checked = at.toTimeString().slice(0, 5)
    this.actionError = ''
    try {
      const { folder, dates, error } = await this.source.index()
      if (error) {
        this.folder = folder || this.folder
        throw error
      }
      if (this.folder && this.folder !== folder) this.clear()
      this.folder = folder
      this.failure = ''
      if (!folder) return
      this.dates = [this.today, ...dates.filter((d) => d < this.today)]
      if (dates.includes(this.today)) {
        try {
          const next = await this.source.read(this.today)
          this.failure = warning(next)
          if (next.articles.length) {
            if (JSON.stringify(next) !== JSON.stringify(this.current)) this.current = next
            return
          }
        } catch (err) {
          this.failure = message(err)
        }
      } else if (this.current?.date === this.today) {
        this.failure = '今日日报文件已不在目录中'
      }
      // Never label fallback articles as today's additions. Stop at a usable cached issue.
      if (this.current?.date === this.today) return
      let previousError = ''
      for (const date of this.dates.slice(1)) {
        if (this.current && date <= this.current.date) return
        try {
          const previous = await this.source.read(date)
          if (previous.articles.length) {
            this.current = previous
            return
          }
          previousError ||= warning(previous)
        } catch (err) {
          previousError ||= message(err)
        }
      }
      if (!this.current && !this.failure && previousError)
        this.failure = '尚未收到今日日报，上一期提示 · ' + previousError
    } catch (err) {
      this.failure = message(err)
    } finally {
      this.busy = false
    }
  }
}
