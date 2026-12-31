import { PageTitle } from '../ui/PageTitle';
import { useEffect, useState } from 'react';
import { api } from '../core/bridge';
import { Field, Fold, Ideas, SaveBar, Text } from '../ui/Fields';
import { PickFolder, PickWho } from '../ui/Pick';
import { every, folderName } from '../core/state';
import type { Agent, Chat, Plan, Team } from '../core/types';
import { type Run, saved, useDraft, quietly } from '../ui/useDraft';

const DAYS = ['Sun', 'Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat'];
const EVERY = [5, 15, 30, 60, 120, 180, 240, 360, 720];
const WEEK = [1, 2, 3, 4, 5, 6, 0];

/** The days in as few words as they take. */
function daysOf(days: number[]) {
  const key = [...days].sort().join('');
  if (key === '0123456') return 'Every day';
  if (key === '12345') return 'Weekdays';
  return WEEK.filter((d) => days.includes(d)).map((d) => DAYS[d]).join(', ') || 'No day';
}

/** Today or later, as this Mac counts days. */
const dayFrom = (ahead: number) => new Date(Date.now() + ahead * 86_400_000).toLocaleDateString('sv');

/** When it comes, in as few words as it takes. */
function timesOf(plan: Plan) {
  if (plan.date) return `${plan.date === dayFrom(0) ? 'Today' : plan.date === dayFrom(1) ? 'Tomorrow' : plan.date}, ${plan.time}`;
  const again = plan.every > 0 ? `, ${every(plan.every)}${plan.until && ` until ${plan.until}`}` : '';
  return `${plan.time}${again} · ${daysOf(plan.days)}`;
}

const IDEAS: { name: string; about: string; plan: Partial<Plan> }[] = [
  { name: 'Remind me once', about: 'A message on this Mac and your phone. No agent, no tokens.', plan: { remind: true, date: 'tomorrow' } },
  {
    name: 'Morning review',
    about: 'Weekdays at 09:00: what changed yesterday, and what could break.',
    plan: { name: 'Morning review', text: "Look at yesterday's changes in this project and list what could break, most serious first." },
  },
  {
    name: 'Weekly check of dependencies',
    about: 'Mondays at 10:00: what is out of date or known to be unsafe.',
    plan: { name: 'Dependencies', time: '10:00', days: [1], text: 'Check the dependencies of this project: what is out of date, what has a known security problem, and what to update first. Change nothing.' },
  },
];

function PlanFields({ plan, agents, teams, folders, onChange }: {
  plan: Plan;
  agents: Agent[];
  teams: Team[];
  folders: string[];
  onChange: (plan: Plan) => void;
}) {
  return (
    <>
      <Field label="What it is">
        <select value={plan.remind ? 'remind' : 'work'} onChange={(e) => onChange({ ...plan, remind: e.target.value === 'remind', agent: plan.agent || (agents.find((a) => a.installed)?.id ?? ''), project: plan.project || (folders[0] ?? '') })}>
          <option value="work">Work for an agent</option>
          <option value="remind">A reminder for you</option>
        </select>
      </Field>
      <Field label={plan.remind ? 'Name (empty: its first line)' : 'Name'}>
        <input value={plan.name} placeholder={plan.remind ? 'Call the bank' : 'Morning review'} onChange={(e) => onChange({ ...plan, name: e.target.value })} />
      </Field>
      <Field label="When">
        <select value={plan.date ? 'once' : 'week'} onChange={(e) => onChange({ ...plan, date: e.target.value === 'once' ? dayFrom(1) : '', every: 0, until: '', on: true })}>
          <option value="week">Every week, on chosen days</option>
          <option value="once">Once</option>
        </select>
      </Field>
      {plan.date ? (
        <Field label="Day">
          <input type="date" value={plan.date} min={dayFrom(0)} onChange={(e) => e.target.value && onChange({ ...plan, date: e.target.value, on: true })} />
        </Field>
      ) : (
        <span />
      )}
      <Field label="Time">
        <input type="time" value={plan.time} onChange={(e) => onChange({ ...plan, time: e.target.value, on: plan.date ? true : plan.on })} />
      </Field>
      {plan.date ? <span /> : <Field label="Again">
        <select value={plan.every} onChange={(e) => onChange({ ...plan, every: Number(e.target.value), until: '' })}>
          <option value={0}>No, once a day</option>
          {EVERY.map((n) => (
            <option key={n} value={n}>
              {every(n).replace('e', 'E')}
            </option>
          ))}
        </select>
      </Field>}
      {plan.every ? (
        <Field label="Until (empty: midnight)">
          <input type="time" value={plan.until} onChange={(e) => onChange({ ...plan, until: e.target.value })} />
        </Field>
      ) : null}
      {!plan.remind && plan.every > 0 && <span />}
      {!plan.remind && <PickWho agent={plan.agent} team={plan.team} agents={agents} teams={teams} onChange={(agent, team) => onChange({ ...plan, agent, team })} />}
      {!plan.remind && <PickFolder project={plan.project} folders={folders} onChange={(project) => onChange({ ...plan, project })} />}
      {!plan.date && <div className="field wide">
        <span>Days</span>
        <div className="toggles" role="group" aria-label="Days">
          {WEEK.map((d) => (
            <button
              key={d}
              aria-pressed={plan.days.includes(d)}
              onClick={() =>
                onChange({
                  ...plan,
                  days: plan.days.includes(d) ? plan.days.filter((x) => x !== d) : [...plan.days, d].sort(),
                })
              }
            >
              {DAYS[d]}
            </button>
          ))}
        </div>
      </div>}
      <Field label={plan.remind ? 'What to remind you of' : 'What to do'} wide>
        <Text
          value={plan.text}
          placeholder={plan.remind ? 'Call the bank about the card.' : "Look at yesterday's changes and list what could break."}
          onChange={(text) => onChange({ ...plan, text })}
        />
      </Field>
    </>
  );
}

/** Without what Henchmen writes into a plan by itself. */
const edited = (plans: Plan[]) => plans.map(({ last: _, error: __, round: ___, chat: ____, ...plan }) => plan);

function Form({ plans, agents, teams, folders, onSave }: {
  plans: Plan[];
  agents: Agent[];
  teams: Team[];
  folders: string[];
  onSave: (plans: Plan[]) => void;
}) {
  const { draft, setDraft, changed, undo } = useDraft('schedule', plans, edited);
  const [open, setOpen] = useState(-1);
  const first = agents.find((a) => a.installed);
  const added = (agent: string): Plan => ({
    id: '',
    name: '',
    agent,
    project: folders[0] ?? '',
    text: '',
    time: '09:00',
    days: [1, 2, 3, 4, 5],
    date: '',
    remind: false,
    on: true,
    every: 0,
    until: '',
    team: '',
  });
  const name = (id: string) => agents.find((a) => a.id === id)?.name ?? id;
  return (
    <>
      {draft.length > 0 && (
        <section className="card folds">
          {draft.map((plan, at) => (
            <Fold
              key={plan.id || `new ${at}`}
              before={
                <input
                  type="checkbox"
                  aria-label={`${plan.name || 'This plan'} is on`}
                  title="On or off"
                  checked={plan.on}
                  onChange={(e) => setDraft(draft.with(at, { ...plan, on: e.target.checked }))}
                />
              }
              name={plan.name || 'New work'}
              about={
                <>
                  {plan.error && (
                    <em>
                      Did not begin on {plan.last}: {plan.error} ·{' '}
                    </em>
                  )}
                  {plan.date && plan.last ? `Done, ${timesOf(plan)}` : timesOf(plan)} ·{' '}
                  {plan.remind ? 'tells you' : (teams.find((t) => t.id === plan.team)?.name ?? name(plan.agent))}
                  {!plan.remind && plan.project && ` · ${folderName(plan.project)}`}
                </>
              }
              open={open === at}
              onToggle={() => setOpen(open === at ? -1 : at)}
            >
              <PlanFields plan={plan} agents={agents} teams={teams} folders={folders} onChange={(next) => setDraft(draft.with(at, next))} />
              <button
                className="wide"
                onClick={() => {
                  setDraft(draft.filter((_, n) => n !== at));
                  setOpen(-1);
                }}
              >
                Remove this work
              </button>
            </Fold>
          ))}
        </section>
      )}
      <button
        disabled={!first}
        onClick={() => {
          if (!first) return;
          setDraft([...draft, added(first.id)]);
          setOpen(draft.length);
        }}
      >
        Add work or a reminder
      </button>
      {first && draft.length < 3 && (
        <Ideas
          all={IDEAS}
          onPick={(at) => {
            const { plan } = IDEAS[at]!;
            setDraft([...draft, { ...added(first.id), ...plan, date: plan.date ? dayFrom(1) : '' }]);
            setOpen(draft.length);
          }}
        />
      )}
      <SaveBar changed={changed} onUndo={undo} onSave={() => onSave(draft)} />
    </>
  );
}

export function SchedulePage({ agents, chats, beat, run }: {
  agents: Agent[];
  chats: Chat[];
  beat: number;
  run: Run;
}) {
  const [plans, setPlans] = useState<Plan[] | null>(null);
  const [teams, setTeams] = useState<Team[]>([]);
  useEffect(() => {
    void quietly(run, async () => setTeams(await api.teams()));
  }, [run]);
  useEffect(() => {
    void quietly(run, async () => setPlans(await api.plans()));
  }, [beat, run]);
  const folders = [...new Set(chats.filter((c) => !c.parent).map((c) => c.project))];

  return (
    <div className="page">
      <header>
        <PageTitle>Schedule</PageTitle>
        <p>
          Work begins a new chat at its time; it reads by itself, and changes and commands wait there for your yes. A reminder only tells you. Henchmen has to be
          open: what came while it was closed begins when you open it that day, and something set for once is never lost.
        </p>
      </header>
      {plans && (
        <Form
          plans={plans}
          agents={agents}
          teams={teams}
          folders={folders}
          onSave={(next) => run(async () => setPlans(saved(await api.setPlans(next))))}
        />
      )}
    </div>
  );
}
