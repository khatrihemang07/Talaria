// Shared sample data for round three mockups. "Now" is Saturday 26 December 2026, 10:20.
window.TALARIA = {
  now: { date: '2026-12-26', label: 'Saturday 26 December', time: '10:20' },
  engine: { name: 'this Mac', status: 'ready' },
  modules: [
    { id: 'mail', name: 'Mail', on: true, desc: 'Reads, sorts and drafts replies to your mail', needs: 'A mail account', met: true },
    { id: 'apply', name: 'Auto Apply', on: true, desc: 'Finds matching roles and prepares applications for your approval', needs: 'An AI connection', met: true },
    { id: 'money', name: 'Transactions', on: true, desc: 'Tracks spending and sorts it into categories', needs: null, met: true },
    { id: 'resume', name: 'Resume', on: false, desc: 'Keeps tailored versions of your resume', needs: 'An AI connection', met: true }
  ],
  attention: [
    { id: 'n1', module: 'apply', title: 'Approve application', subject: 'Product Engineer at Northwind', since: 'waiting 2 h', action: 'Approve', ref: 'a1' },
    { id: 'n2', module: 'mail', title: 'Reply to Priya Raman', subject: 'Interview on Tuesday?', since: '38 min', action: 'Reply', ref: 'm1' },
    { id: 'n3', module: 'money', title: 'Categorise payment', subject: 'Kestrel Coffee, 6.40', since: 'today', action: 'Categorise', ref: 't1' }
  ],
  mail: [
    { id: 'm1', from: 'Priya Raman', org: 'Fieldnote', subject: 'Interview on Tuesday?', at: '09:42', unread: true, body: ['Hi Sam,', 'Thanks for sending your application. The team enjoyed reading it, and we would like to set up a first conversation.', 'Would Tuesday at 14:00 or 16:30 suit you? It should take about 45 minutes on a video call, with me and one of our engineers.', 'Let me know which works and I will send the invitation.', 'Priya'], draft: 'Hi Priya,\n\nThank you, I would be glad to talk. Tuesday at 14:00 works well for me.\n\nSam' },
    { id: 'm2', from: 'Jonas Weld', org: '', subject: 'Contract draft, second pass', at: '08:15', unread: true, body: ['Morning Sam,', 'I have been through the draft again. The notice period is now four weeks on both sides, and I removed the clause about equipment.', 'The only open question is the start date. Could you confirm it by Wednesday?', 'Jonas'], draft: 'Hi Jonas,\n\nThanks for the changes, they look right to me. I will confirm the start date by Wednesday.\n\nSam' },
    { id: 'm3', from: 'Lumen Energy', org: '', subject: 'Your December statement', at: 'Yesterday', unread: true, body: ['Hello,', 'Your December statement is ready to view. Your next payment is due on 4 January and will be collected automatically.', 'Lumen Energy'] },
    { id: 'm4', from: 'Aiko Mori', org: '', subject: 'Photos from the ridge walk', at: 'Yesterday', unread: true, body: ['Hi Sam,', 'I finally sorted the photos from the ridge. The one of you arguing with the map is my favourite.', 'Shall we do the longer route in spring?', 'Aiko'], draft: 'Hi Aiko,\n\nThese are great, thank you. Yes to the longer route in spring.\n\nSam' },
    { id: 'm5', from: 'City Library', org: '', subject: 'Two loans due Friday', at: 'Tue', unread: false, body: ['Hello,', 'Two items on your card are due back on Friday 1 January. You can renew them online if nobody else has asked for them.', 'City Library'] },
    { id: 'm6', from: 'Tomas Lind', org: '', subject: 'Re: Desk for the spare room', at: 'Tue', unread: false, body: ['Hi Sam,', 'The desk is yours if you can collect it. Any evening after the holidays is fine.', 'Tomas'] },
    { id: 'm7', from: 'Harbour Dental', org: '', subject: 'Your appointment on 12 January', at: 'Mon', unread: false, body: ['Hello,', 'This is a reminder of your check-up on Tuesday 12 January at 08:40.', 'Harbour Dental'] },
    { id: 'm8', from: 'Elif Kaya', org: '', subject: 'Notes from Thursday', at: 'Sun', unread: false, body: ['Hi Sam,', 'My notes are below. The main decision was to move the review to the second week of January.', 'Elif'] }
  ],
  // 12 applied in total: 1 interview, 3 in review, 8 applied. a1 is not sent yet, so it is not counted.
  applications: [
    { id: 'a1', role: 'Product Engineer', company: 'Northwind', place: 'Remote', status: 'Needs approval', at: '08:20', match: ['Five years building web products', 'Has led small teams', 'Overlaps with your preferred hours'], gap: 'Asks for Go, which is not on your resume', note: 'I like building products from the first sketch to the support inbox, and Northwind gives engineers that whole span. In my last role I led a team of three through a rebuild that halved our response times.' },
    { id: 'a2', role: 'Frontend Engineer', company: 'Fieldnote', place: 'Hybrid', status: 'Interview', at: '18 Dec' },
    { id: 'a3', role: 'Software Engineer', company: 'Marlow Systems', place: 'Remote', status: 'In review', at: '17 Dec' },
    { id: 'a4', role: 'Product Engineer', company: 'Oakline', place: 'On site', status: 'In review', at: '16 Dec' },
    { id: 'a5', role: 'Full Stack Engineer', company: 'Tidewater', place: 'Remote', status: 'In review', at: '15 Dec' },
    { id: 'a6', role: 'UI Engineer', company: 'Pinecrest', place: 'Remote', status: 'Applied', at: '23 Dec' },
    { id: 'a7', role: 'Product Engineer', company: 'Arden Labs', place: 'Hybrid', status: 'Applied', at: '23 Dec' },
    { id: 'a8', role: 'Software Engineer', company: 'Bellweather', place: 'Remote', status: 'Applied', at: '22 Dec' },
    { id: 'a9', role: 'Frontend Engineer', company: 'Copperfield', place: 'On site', status: 'Applied', at: '22 Dec' },
    { id: 'a10', role: 'Design Engineer', company: 'Lantern', place: 'Remote', status: 'Applied', at: '21 Dec' },
    { id: 'a11', role: 'Software Engineer', company: 'Greystone', place: 'Hybrid', status: 'Applied', at: '21 Dec' },
    { id: 'a12', role: 'Product Engineer', company: 'Sable', place: 'Remote', status: 'Applied', at: '20 Dec' },
    { id: 'a13', role: 'Web Engineer', company: 'Juniper Row', place: 'Remote', status: 'Applied', at: '19 Dec' }
  ],
  budget: { month: 'December', limit: 1800.00, spent: 1284.60, byCategory: [['Rent', 820.00], ['Groceries', 236.20], ['Eating out', 134.40], ['Transport', 94.00]] },
  // t1 has no category yet, so it is not in the totals until categorised (then 1,291.00).
  transactions: [
    { id: 't1', payee: 'Kestrel Coffee', at: 'Today', amount: 6.40, category: null, suggest: 'Eating out' },
    { id: 't2', payee: 'Corner Market', at: '24 Dec', amount: 84.35, category: 'Groceries' },
    { id: 't3', payee: 'Metro pass', at: '23 Dec', amount: 49.00, category: 'Transport' },
    { id: 't4', payee: 'Olive and Thyme', at: '22 Dec', amount: 46.80, category: 'Eating out' },
    { id: 't5', payee: 'Corner Market', at: '19 Dec', amount: 62.10, category: 'Groceries' },
    { id: 't6', payee: 'Rail ticket', at: '18 Dec', amount: 27.00, category: 'Transport' },
    { id: 't7', payee: 'Noodle House', at: '17 Dec', amount: 32.50, category: 'Eating out' },
    { id: 't8', payee: 'Green Grocer', at: '13 Dec', amount: 51.25, category: 'Groceries' },
    { id: 't9', payee: 'City Cabs', at: '12 Dec', amount: 18.00, category: 'Transport' },
    { id: 't10', payee: 'The Lamp Room', at: '11 Dec', amount: 28.00, category: 'Eating out' },
    { id: 't11', payee: 'Corner Market', at: '6 Dec', amount: 38.50, category: 'Groceries' },
    { id: 't12', payee: 'Sunday Bakery', at: '5 Dec', amount: 27.10, category: 'Eating out' },
    { id: 't13', payee: 'Rent', at: '1 Dec', amount: 820.00, category: 'Rent' }
  ],
  resumes: [
    { id: 'r1', name: 'General', edited: '20 Dec', usedBy: 8 },
    { id: 'r2', name: 'Product engineering', edited: '23 Dec', usedBy: 4 }
  ],
  connections: [
    { id: 'c1', name: 'Claude Code', kind: 'Local command', detail: 'claude', status: 'Working', isDefault: true },
    { id: 'c2', name: 'Home server', kind: 'OpenAI-compatible endpoint', detail: 'http://localhost:11434/v1', status: 'Not tested', isDefault: false }
  ]
};
