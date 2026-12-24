import { http, httpErrorToHuman, useExtensionTranslation } from '@pterodactyl/sdk';
import { useQuery } from '@tanstack/react-query';
import { useEffect, useState } from 'react';

type Words = { [key: string]: string | Words };
type Say = (key: string, values?: Record<string, string | number>) => string;

const file = 'ext-node::ui';
/** So long an answer may take, in milliseconds. */
const patience = 8000;

const load = async (language: string): Promise<Words> =>
    (await http.get<Record<string, Record<string, Words>>>('/locales/locale.json', { params: { locale: language, namespace: file }, timeout: patience })).data[language]?.[file] ?? {};

const find = (words: Words | undefined, key: string) => {
    const found = key.split('.').reduce<string | Words | undefined>((at, part) => (typeof at === 'object' ? at[part] : undefined), words);
    return typeof found === 'string' ? found : undefined;
};

/** The only words that stand in the code: they are for the moment in which no others came. */
const none: Record<string, [string, string]> = {
    en: ['The words of this page did not arrive.', 'Try again'],
    ar: ['لم تصل نصوص هذه الصفحة.', 'أعد المحاولة'],
    de: ['Die Texte dieser Seite sind nicht angekommen.', 'Erneut versuchen'],
    fr: ['Les textes de cette page ne sont pas arrivés.', 'Réessayer'],
    es: ['Los textos de esta página no han llegado.', 'Reintentar'],
    ru: ['Тексты этой страницы не загрузились.', 'Повторить'],
    zh: ['此页面的文字未能加载。', '重试'],
};

/**
 * The words of resources/lang/<language>/ui.php.
 *
 * In any language but English the panel asks for two at once ("ar+en"), which its own route refuses, and the names of the
 * words would be shown. Only then, or when the panel waits for them too long, they are fetched here, one language at a time:
 * English takes the place of a language that fails.
 */
export function useWords() {
    const { t: panel, ready, locale } = useExtensionTranslation('ui');
    // That route knows languages by two letters.
    const language = locale.slice(0, 2).toLowerCase();
    const [late, setLate] = useState(false);
    useEffect(() => {
        if (ready) return;
        const timer = setTimeout(() => setLate(true), patience);
        return () => clearTimeout(timer);
    }, [ready]);
    // Also while the panel is not ready: its `t` gives the names of the words back then.
    const missing = panel('title') === 'title';
    const { data, isError, isFetching, refetch } = useQuery({
        queryKey: ['node', 'words', language],
        queryFn: async () => {
            const both = await Promise.all([language, 'en'].map((one) => load(one).catch((): Words => ({}))));
            if (!both.some((words) => find(words, 'title'))) throw new Error('No words');
            return both;
        },
        enabled: missing && (ready || late),
        retry: false,
        staleTime: Number.POSITIVE_INFINITY,
    });
    // Nothing rather than the name of a word, until they are here.
    const own: Say = (key, values = {}) => (find(data?.[0], key) ?? find(data?.[1], key) ?? '').replace(/\{\{\s*(\w+)\s*\}\}/g, (all, name: string) => String(values[name] ?? all));
    const say: Say = missing ? own : panel;
    const dir = language === 'ar' ? ('rtl' as const) : undefined;
    // The panel stays left to right. These marks keep a sentence in its own direction, also in a title, and a name in it in its own.
    const inOrder: Say = (key, values = {}) => {
        const text = say(key, Object.fromEntries(Object.entries(values).map(([name, value]) => [name, typeof value === 'string' ? `\u2068${value}\u2069` : value])));
        return text && `\u2067${text}\u2069`;
    };
    const said = dir ? inOrder : say;
    /** What went wrong, in words: the browser itself only says "Network Error". */
    const problem = (error: unknown) => {
        const status = (error as { response?: { status?: number } } | null)?.response?.status;
        if (status === undefined) return said('no_answer');
        return ((status < 500 || status === 503) && httpErrorToHuman(error).trim()) || said('failed');
    };
    const [lost, again] = none[language] ?? (none.en as [string, string]);
    return { t: said, problem, dir, language, ready: !missing || data !== undefined, lost: missing && isError ? { text: lost, again, retry: () => void refetch(), busy: isFetching } : null };
}

/** "Backups Plus, Scanner", with the comma of the language. */
export const listed = (all: string[], language: string) => all.map((one) => `\u2068${one}\u2069`).join(language === 'ar' ? '، ' : language === 'zh' ? '、' : ', ');

/** The first ports of a list that may be long. They read from the left in every language. */
export const some = (ports: string[]) => ports.slice(0, 8).join(', ') + (ports.length > 8 ? ', …' : '');

const dates = (language: string) => (language === 'en' ? 'en-GB' : language);
/** "10 Dec 2026": the American order can be read in two ways. */
export const day = (time: number, language: string) => new Intl.DateTimeFormat(dates(language), { day: 'numeric', month: 'short', year: 'numeric' }).format(time);
export const clock = (time: number, language: string) => new Intl.DateTimeFormat(dates(language), { hour: '2-digit', minute: '2-digit' }).format(time);
