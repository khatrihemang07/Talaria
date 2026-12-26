/** Answers being written, and sending them: the same on the questions screen and on a job. */
import type { Action, Drafts } from '../../lib/modules/types';
import { acts } from './adapter';
import type { ApplyGiven, ApplyQuestion, ApplyScope } from './types';

export const valueKey = (id: string) => `apply:value:${id}`;
export const scopeKey = (id: string) => `apply:scope:${id}`;
export const fieldId = (id: string) => `apply-q-${id}`;

/** Several chosen options travel as one line each. */
export const chosen = (value: string) => value.split('\n').filter(Boolean);
export const joined = (values: string[]) => values.join('\n');

export const answerOf = (question: ApplyQuestion, read: (key: string) => string | undefined) =>
  read(valueKey(question.id)) ?? question.suggested ?? '';
export const scopeOf = (question: ApplyQuestion, read: (key: string) => string | undefined) =>
  (read(scopeKey(question.id)) as ApplyScope | undefined) ?? question.scope;

export function given(
  questions: ApplyQuestion[],
  read: (key: string) => string | undefined,
): ApplyGiven[] {
  return questions.flatMap((q) => {
    const value = answerOf(q, read).trim();
    return value ? [{ id: q.id, value, scope: scopeOf(q, read) }] : [];
  });
}

/** What is answered goes; while anything is left open the item stays for it. */
export function sendAnswers(questions: ApplyQuestion[], drafts: Drafts) {
  const answers = given(questions, (key) => drafts.get(key));
  const partly = answers.length < questions.length;
  const action: Action = {
    label: 'Send answers',
    style: 'primary',
    main: true,
    stays: partly && answers.length > 0,
    spends: partly && answers.length > 0,
    check: () =>
      answers.length
        ? null
        : { field: fieldId(questions[0]!.id), message: 'Answer at least one question.' },
    act: () => acts.answer(answers),
  };
  const spent = answers.flatMap((a) => [valueKey(a.id), scopeKey(a.id)]);
  return { action, spent };
}
