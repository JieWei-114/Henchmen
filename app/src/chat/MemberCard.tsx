import { useState } from 'react';
import { Answer } from './Answer';
import { ChangeCard } from './ChangeCard';
import { SpentLine } from './SpentLine';
import { type Thread, statusText, turnOf } from '../core/state';
import { Aside } from './Aside';
import { ToolCard } from './ToolCard';
import type { Member } from '../core/types';

interface Props {
  member: Member;
  answer: string;
  /** Its steps, when they are known. */
  thread?: Thread;
  onOpen: (chat: string) => void;
  /** Goes to the chat that was asked. */
  onVisit?: (chat: string) => void;
  /** Each yes is for this one time only. */
  once?: boolean;
  /** The user takes what it changed, or leaves it. */
  onSettle: (take: boolean) => Promise<unknown>;
  /** Takes it out of the folder again; only on the Mac. */
  onUndo?: () => Promise<unknown>;
  onDecide: (chat: string, approval: string, allow: boolean, remember: boolean) => void;
  /** A word to it while it works. */
  onSay?: (chat: string, text: string) => Promise<boolean>;
}

/** A helper at work: closed, it shows its task and whatever waits for the user. */
export function MemberCard({ member, answer, thread, once, onOpen, onVisit, onSettle, onUndo, onDecide, onSay }: Props) {
  const [open, setOpen] = useState(false);
  const [telling, setTelling] = useState(false);
  const known = turnOf(thread, member.turn);
  const steps = (known ?? []).filter((i) => i.tool || i.kind === 'error' || i.kind === 'note');
  const shown = open ? steps : steps.filter((i) => i.tool?.status === 'waiting');
  const working = member.status === 'running';
  const { change } = member;
  const waiting = change?.review === 'waiting' || steps.some((i) => i.tool?.status === 'waiting');
  const doing = thread?.running && known?.length ? (thread.status ?? (steps.length ? `${steps.length} steps` : 'Working…')) : 'Waiting for its turn';

  return (
    <div className={`tool member ${waiting ? 'waiting' : member.status}`}>
      <button
        className="head"
        aria-expanded={open}
        onClick={() => {
          if (!open && !known) onOpen(member.chat);
          setOpen(!open);
        }}
      >
        <span className="verb">
          {member.agent}
          {member.note && <small> {member.note}</small>}
        </span>
        <span className="task">{open ? member.task : member.task.split('\n')[0]}</span>
        {member.changes && !change && <span className="count">may edit</span>}
        {change && <span className="count">{change.review === 'taken' ? 'brought in' : change.undone ? 'taken out again' : change.review === 'left' ? 'left out' : 'own copy'}</span>}
        {!working && <SpentLine spent={member.spent} />}
        <span className="status">
          {waiting ? statusText.waiting : working ? doing : statusText[member.status]}
        </span>
      </button>
      {shown.length > 0 && (
        <div className="steps">
          {shown.map((item) =>
            item.tool ? (
              <ToolCard
                key={item.id}
                tool={item.tool}
                once={once}
                onDecide={(...decision) => onDecide(member.chat, ...decision)}
                onSay={onSay && ((text) => onSay(member.chat, text))}
              />
            ) : (
              <div key={item.id} className={`item ${item.kind}`}>
                {item.text}
              </div>
            ),
          )}
        </div>
      )}
      {working && thread?.running && onSay && !member.elsewhere && (
        <div className="ask">
          {telling ? (
            <Aside label={`Tell ${member.agent}`} placeholder="It reads this at its next step" button="Tell it" onClose={() => setTelling(false)} onSay={(text) => onSay(member.chat, text)} />
          ) : (
            <button className="ghost" onClick={() => setTelling(true)}>
              Tell {member.agent} something
            </button>
          )}
        </div>
      )}
      {open && member.given && (
        <details className="given">
          <summary>All it was told</summary>
          <pre>{member.given}</pre>
        </details>
      )}
      {open && answer && (
        <div className="answer item text">
          <Answer text={answer} />
        </div>
      )}
      {open && member.elsewhere && onVisit && (
        <footer>
          <button onClick={() => onVisit(member.chat)}>Go to that chat</button>
        </footer>
      )}
      {change && (open || change.review === 'waiting') && <ChangeCard change={change} onSettle={onSettle} onUndo={onUndo} />}
    </div>
  );
}
