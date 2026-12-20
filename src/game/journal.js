/* =========================================================
   JOURNAL — the story, unlocked chapter by chapter and kept forever.
   Mixed into G (engine.js); `this` is the engine.
   ========================================================= */
import { CHAPTERS, CHAPTER_MAP, MEMORIES, NAMED, KNOWN_NAMES, rollNames, rollName } from './data/journal.js'
import { applyStoryNames } from '../i18n/index.js'
import { QUESTS } from './data/progression.js'
import { STORY_REGION, storyGoalPath } from './data/world.js'

export const journalState = () => ({
  // names: the characters' names rolled for this save · chapters: id -> when it was unlocked · read: ids already read
  journal: { names: null, chapters: {}, read: {} },
})

export const journal = {
  ensureJournal() {
    const j = this.s.journal
    if (!j.names) j.names = rollNames()
    // Characters added after the save was made get a name of their own, or the one the game already knew
    for (const [id, kind] of Object.entries(NAMED)) {
      if (j.names[id]) continue
      if (KNOWN_NAMES[id]) { j.names[id] = KNOWN_NAMES[id]; continue }
      let n
      do n = rollName(Math.random, kind)
      while (Object.values(j.names).includes(n))
      j.names[id] = n
    }
    j.chapters ||= {}
    j.read ||= {}
    // Every text of the game names the king and the archmage as this game knows them
    applyStoryNames(j.names)
    return j
  },
  // Names used in the texts; Morwen's belongs to history and stays fixed
  journalNames() { return { ...this.ensureJournal().names, morwen: 'Morwen' } },
  chapterUnlocked(id) { return !!this.s.journal.chapters[id] },
  // The one next thing worth doing, for the goal bar: a quest to hand in, the ending to choose,
  // or else the next page of the story
  nextGoal() {
    const q = QUESTS.find(x => this.questReady(x))
    if (q) return { kind: 'quest', to: '/quests', icon: 'scroll-unfurled', quest: q }
    if (this.canChooseEnding?.()) return { kind: 'ending', to: '/crown', icon: 'crown' }
    // Omens come by luck, so waiting for one is no goal
    const c = CHAPTERS.find(x => x.act !== 'festivals' && !x.ending && x.hint !== 'firstOmen' && !this.chapterUnlocked(x.id))
    if (!c) return null
    const region = STORY_REGION[c.hint]
    return { kind: 'story', to: storyGoalPath(c.hint), icon: c.icon, hint: c.hint, act: c.act, region }
  },
  // A memory of each life lived, and one of each race a life was completed with
  memoryUnlocked(m) { return m.race ? (this.s.ascension?.races?.[m.race] || 0) > 0 : (this.s.ascension?.count || 0) >= m.n },
  // Everything new the hero has not opened yet: chapters, and memories of past lives
  journalUnread() {
    const j = this.s.journal
    let n = 0
    for (const id in j.chapters) if (!j.read[id]) n++
    for (const m of MEMORIES) if (this.memoryUnlocked(m) && !j.read[m.id]) n++
    return n
  },
  readJournal(id) { this.s.journal.read[id] = true },
  // Called on a timer; unlocks every chapter whose moment has come. `quiet` (on load) skips the fanfare,
  // so a save from before the journal does not announce everything at once
  checkJournal(quiet = false) {
    this.checkCrown?.(quiet)
    const j = this.ensureJournal()
    for (const c of CHAPTERS) {
      if (j.chapters[c.id]) continue
      let ok = false
      try { ok = c.check(this) } catch { ok = false }
      if (!ok) continue
      j.chapters[c.id] = Date.now()
      // The first page is there from the start: no fanfare for it
      if (quiet || c.id === 'awakening') continue
      this.log(c.icon, 'log.chapter', { chapter: '@chapter:' + c.id })
      this.emit('chapter', CHAPTER_MAP[c.id])
    }
  },
}
