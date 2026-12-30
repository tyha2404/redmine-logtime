# Seeds a local Redmine that mimics the real setup: BA-created parent issues,
# developer sub-tasks, a shared leave issue, and some October 2026 time entries.
# Idempotent: re-running only prints the developer API key.

Setting.rest_api_enabled = '1'
Redmine::DefaultData::Loader.load('en') unless Tracker.exists?

def make_user(login, first, last)
  User.find_by_login(login) || User.new(firstname: first, lastname: last, mail: "#{login}@example.test").tap do |u|
    u.login = login
    u.password = u.password_confirmation = 'password123'
    u.status = User::STATUS_ACTIVE
    u.save!
  end
end

ba  = make_user('ba1', 'BA', 'B')
dev = make_user('dev1', 'Dev', 'A')

# Lets developers undo their own entries (default Developer role cannot).
Role.find_by(name: 'Developer')&.add_permission!(:edit_own_time_entries)

# Leave the way HR runs it: a project per kind of leave, a parent issue per month in each. Runs on
# every seed, so databases seeded before get it too.
def seed_leave(ba, dev)
  status = IssueStatus.order(:position).first
  support = Tracker.find_by(name: 'Support') || Tracker.first
  today = Date.today
  [['Annual Leave', 'annual-leave', 'Xin nghỉ phép'], ['Sick Leave', 'sick-leave', 'Xin nghỉ đột xuất']].each do |name, identifier, subject|
    project = Project.find_by(identifier: identifier) || Project.create!(name: name, identifier: identifier, is_public: false)
    project.trackers = Tracker.all
    project.enabled_module_names = %w[issue_tracking time_tracking]
    project.save!
    [[ba, 'Manager'], [dev, 'Developer']].each do |user, role|
      next if Member.exists?(project_id: project.id, user_id: user.id)

      Member.new(project: project, user: user, role_ids: [Role.find_by!(name: role).id]).save!
    end
    # This month, next month, and October 2026 (the month the sample entries use).
    [today, today >> 1, Date.new(2026, 10, 1)].map { |d| format('%s Tháng %02d.%d', subject, d.month, d.year) }.uniq.each do |title|
      next if Issue.exists?(project_id: project.id, subject: title)

      Issue.create!(project: project, tracker: support, subject: title, author: ba, status: status,
                    priority: IssuePriority.default || IssuePriority.first)
    end
  end
end

# A project whose sub-tasks need "Epic type", as some companies set Redmine up: Redmine refuses a
# sub-task without it. The field belongs to this project only. Runs on every seed.
def seed_required_field(ba, dev)
  project = Project.find_by(identifier: 'san-thuong-mai') ||
            Project.create!(name: 'Sàn thương mại', identifier: 'san-thuong-mai', is_public: false)
  project.trackers = Tracker.all
  project.enabled_module_names = %w[issue_tracking time_tracking]
  project.save!
  [[ba, 'Manager'], [dev, 'Developer']].each do |user, role|
    next if Member.exists?(project_id: project.id, user_id: user.id)

    Member.new(project: project, user: user, role_ids: [Role.find_by!(name: role).id]).save!
  end
  task = Tracker.find_by!(name: 'Task')
  field = IssueCustomField.find_by(name: 'Epic type') ||
          IssueCustomField.create!(name: 'Epic type', field_format: 'list', possible_values: %w[Backend Frontend],
                                   is_required: true, is_for_all: false, is_filter: true, visible: true)
  field.trackers = [task]
  project.issue_custom_fields = [field]
  project.save!
  return if Issue.exists?(project_id: project.id, subject: 'Sàn thương mại điện tử')

  feature = Tracker.find_by!(name: 'Feature')
  priority = IssuePriority.default || IssuePriority.first
  parent = Issue.create!(project: project, tracker: feature, subject: 'Sàn thương mại điện tử', author: ba,
                         status: feature.default_status, priority: priority)
  %w[Backend Frontend].each do |kind|
    child = Issue.new(project: project, tracker: task, subject: "[#{kind}] Giỏ hàng", author: dev, assigned_to: dev,
                      status: task.default_status, priority: priority)
    child.parent_issue_id = parent.id
    child.custom_field_values = { field.id => kind }
    child.save!
  end
end

if Project.exists?(identifier: 'du-an-abc')
  seed_leave(ba, dev)
  seed_required_field(ba, dev)
  puts "Already seeded. dev1 API key: #{dev.api_key}"
  exit
end

open_status = IssueStatus.order(:position).first
priority = IssuePriority.default || IssuePriority.first

task = Tracker.find_by(name: 'Task') || Tracker.create!(name: 'Task', default_status: open_status)
WorkflowRule.copy(Tracker.find_by(name: 'Bug'), nil, [task], nil) if WorkflowRule.where(tracker_id: task.id).none?

def make_project(name, identifier, members)
  Project.create!(name: name, identifier: identifier, is_public: false).tap do |p|
    p.trackers = Tracker.all
    p.enabled_module_names = %w[issue_tracking time_tracking]
    p.save!
    members.each do |user, role_name|
      Member.new(project: p, user: user, role_ids: [Role.find_by!(name: role_name).id]).save!
    end
  end
end

salex = make_project('Dự án ABC', 'du-an-abc', [[ba, 'Manager'], [dev, 'Developer']])
internal = make_project('Nội bộ', 'noi-bo', [[dev, 'Developer']])

def make_issue(project, tracker, subject, author, assignee: nil, parent: nil)
  Issue.new(project: project, tracker: tracker, subject: subject, author: author,
            status: tracker.default_status, priority: IssuePriority.default || IssuePriority.first).tap do |i|
    i.assigned_to = assignee
    i.parent_issue_id = parent&.id
    i.save!
  end
end

feature = Tracker.find_by!(name: 'Feature')
cong_no = make_issue(salex, feature, 'Quản lý công nợ khách hàng', ba)
su_kien = make_issue(salex, feature, 'Module Sự kiện', ba)
make_issue(salex, feature, 'Báo cáo doanh số theo vùng', ba)
fe_cong_no = make_issue(salex, task, '[FE] Màn hình danh sách công nợ', dev, assignee: dev, parent: cong_no)
review_su_kien = make_issue(salex, task, 'Review Module Sự kiện', dev, assignee: dev, parent: su_kien)
leave = make_issue(internal, Tracker.find_by!(name: 'Support'), 'Nghỉ phép', ba)

dev_activity = TimeEntryActivity.find_by(name: 'Development') || TimeEntryActivity.first

def log(user, issue, date, hours, activity, comment)
  TimeEntry.new(project: issue.project, issue: issue, spent_on: Date.parse(date), hours: hours,
                activity: activity, comments: comment).tap do |t|
    t.user = user
    t.author = user
    t.save!
  end
end

log(dev, fe_cong_no,     '2026-10-19', 8, dev_activity, 'Màn hình danh sách')
log(dev, fe_cong_no,     '2026-10-20', 3, dev_activity, 'Filter + paging')
log(dev, review_su_kien, '2026-10-20', 2, dev_activity, 'Review PR')
log(dev, leave,          '2026-10-21', 8, dev_activity, 'Nghỉ phép')
log(dev, fe_cong_no,     '2026-10-23', 6, dev_activity, 'Fix bug')
log(dev, review_su_kien, '2026-10-23', 3, dev_activity, 'Review')
log(dev, fe_cong_no,     '2026-10-26', 5, dev_activity, 'Sửa feedback công nợ')
log(dev, review_su_kien, '2026-10-26', 3, dev_activity, 'Review Module Sự kiện')
log(dev, fe_cong_no,     '2026-10-27', 4, dev_activity, 'Sửa feedback công nợ')

seed_leave(ba, dev)
seed_required_field(ba, dev)

puts "Seeded. Leave issue ##{leave.id}. dev1 API key: #{dev.api_key}"
