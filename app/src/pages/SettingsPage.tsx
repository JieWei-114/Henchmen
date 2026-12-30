import { PageTitle } from '../ui/PageTitle';
import { useEffect, useState } from 'react';
import { api } from '../core/bridge';
import { Remove, SaveBar, Setting, Table, Text } from '../ui/Fields';
import { THEMES, type Theme, setTheme, theme } from '../core/theme';
import type { Command, Config } from '../core/types';
import { type Run, saved, useDraft, quietly } from '../ui/useDraft';

const LIMITS: { id: keyof Config['limits']; name: string; about: string; most: number }[] = [
  { id: 'helpers_at_once', name: 'Helpers at the same time', about: '1 to 8, over all chats', most: 8 },
  { id: 'parts_a_message', name: 'Parts of one message', about: '1 to 50: how often helpers are given work for it', most: 50 },
  { id: 'plan_percent', name: 'Stop at % of a plan', about: 'Nothing new begins above it. 100: no limit', most: 100 },
];

/** Those of the list go on one after the other; another company then reads what was said, so nobody is on it at first. */
function Takeover({ config, onChange }: { config: Config; onChange: (takeover: string[]) => void }) {
  const { agents, takeover } = config;
  const left = agents.filter((a) => !takeover.includes(a.id));
  return (
    <>
      <h2>When a plan is used up</h2>
      <p>
        The next agent here goes on in the same chat by itself, and the chat says who and why. It is told what was said so far, so list only those
        that may read it. An offline folder stays with local agents, and two agents of one plan never take turns.
      </p>
      <section className="card">
        {takeover.map((id, at) => (
          <div key={id} className="setting">
            <span>
              <b>
                {at + 1}. {agents.find((a) => a.id === id)?.name ?? id}
              </b>
            </span>
            <span className="actions">
              <button disabled={at === 0} onClick={() => onChange(takeover.with(at, takeover[at - 1]!).with(at - 1, id))}>
                Earlier
              </button>
              <button onClick={() => onChange(takeover.filter((x) => x !== id))}>Remove</button>
            </span>
          </div>
        ))}
        {left.length > 0 && (
          <Setting name={takeover.length ? 'And after that' : 'Nobody yet: the chat waits until the plan starts again'}>
            <select value="" onChange={(e) => e.target.value && onChange([...takeover, e.target.value])}>
              <option value="">Add an agent…</option>
              {left.map((a) => (
                <option key={a.id} value={a.id}>
                  {a.name}
                </option>
              ))}
            </select>
          </Setting>
        )}
      </section>
    </>
  );
}

function Form({ config, commands, onSave }: {
  config: Config;
  commands: Command[];
  onSave: (config: Config, commands: Command[]) => void;
}) {
  const c = useDraft('settings', config, (c) => [c.limits, c.local_ports, c.takeover]);
  const list = useDraft('commands', commands);
  const { limits, local_ports } = c.draft;
  return (
    <>
      <h2>Limits</h2>
      <section className="card">
        {LIMITS.map(({ id, name, about, most }) => (
          <Setting key={id} name={name} about={about}>
            <input
              type="number"
              min={1}
              max={most}
              value={limits[id] || ''}
              onChange={(e) =>
                c.setDraft({ ...c.draft, limits: { ...limits, [id]: Math.round(Number(e.target.value)) } })
              }
            />
          </Setting>
        ))}
        <Setting name="Ports for agents on this Mac" about="They have no internet. A test database here, say: 5432">
          <input
            value={local_ports.join(', ')}
            placeholder="None"
            onChange={(e) =>
              c.setDraft({ ...c.draft, local_ports: e.target.value ? e.target.value.split(/,\s*/) : [] })
            }
          />
        </Setting>
      </section>
      <Takeover config={c.draft} onChange={(takeover) => c.setDraft({ ...c.draft, takeover })} />
      <h2>Commands</h2>
      <p>Type / and the name in a chat to send the text. What you write after the name is added to it.</p>
      <Table columns="140px minmax(0, 1fr)" names={['Name', 'Text']}>
        {list.draft.map((command, at) => (
          <div key={at}>
            <input
              aria-label="Name"
              value={command.name}
              onChange={(e) => list.setDraft(list.draft.with(at, { ...command, name: e.target.value }))}
            />
            <Text
              aria-label="Text"
              value={command.text}
              onChange={(text) => list.setDraft(list.draft.with(at, { ...command, text }))}
            />
            <Remove what={`/${command.name}`} onClick={() => list.setDraft(list.draft.filter((_, n) => n !== at))} />
          </div>
        ))}
      </Table>
      <button onClick={() => list.setDraft([...list.draft, { name: '', text: '' }])}>Add a command</button>
      <SaveBar
        changed={c.changed || list.changed}
        onUndo={() => {
          c.undo();
          list.undo();
        }}
        onSave={() => onSave(c.draft, list.draft)}
      />
    </>
  );
}

export function SettingsPage({ commands, run, onCommands }: {
  commands: Command[];
  run: Run;
  onCommands: (commands: Command[]) => void;
}) {
  const [config, setConfig] = useState<Config | null>(null);
  const [look, setLook] = useState(theme);
  useEffect(() => {
    void quietly(run, async () => setConfig(await api.config()));
  }, [run]);

  return (
    <div className="page">
      <header>
        <PageTitle>General</PageTitle>
      </header>
      <section className="card">
        <Setting name="Colours">
          <select
            value={look}
            onChange={(e) => {
              const next = e.target.value as Theme;
              setTheme(next);
              setLook(next);
            }}
          >
            {Object.entries(THEMES).map(([id, label]) => (
              <option key={id} value={id}>
                {label}
              </option>
            ))}
          </select>
        </Setting>
      </section>
      {config && (
        <Form
          config={config}
          commands={commands}
          onSave={(next, list) =>
            run(async () => {
              onCommands(saved(await api.setCommands(list)));
              const { limits, local_ports, takeover } = next;
              setConfig(saved(await api.setConfig({ ...(await api.config()), limits, local_ports, takeover })));
            })
          }
        />
      )}
    </div>
  );
}
