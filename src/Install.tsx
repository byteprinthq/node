import { Alert, Button, CopyOnClick, Dialog, Input, Label, Spinner, Switch } from '@pterodactyl/sdk';
import { keepPreviousData, useQuery } from '@tanstack/react-query';
import { useEffect, useRef, useState } from 'react';
import { type Extra, lacksPorts, makeCommand, type NodeRow, type State, type Way } from './api';
import Command from './Command';
import { clock, some, useWords } from './words';

interface Props {
    node: NodeRow;
    way: Way;
    signed: boolean;
    state: State | undefined;
    onClose: () => void;
}

/** One command to paste on the machine. The box sees by itself when the program answers. */
export default function Install({ node, way, signed, state, onClose }: Props) {
    const { t, problem, dir, language } = useWords();
    const connect = way === 'connect';
    const [extras, setExtras] = useState<Extra[]>([]);
    const [from, setFrom] = useState('');
    // A panel without https: only for somebody who says yes to that.
    const [plain, setPlain] = useState(false);
    const [aside, setAside] = useState(true);
    // When the box was opened, so that an older connection does not count as success.
    const [before] = useState(state);
    const done = state?.state === 'fine' && (connect ? state.since !== before?.since : state.info?.started !== before?.info?.started);
    const fresh = useRef(false);
    const [renewed, setRenewed] = useState(false);
    // The choices only change what stands behind the code. The code itself stays good until it is used or has run out.
    const { data, error, isFetching, isPlaceholderData, dataUpdatedAt, refetch } = useQuery({
        queryKey: ['node', 'command', node.id, way, extras.join(), from, plain, aside],
        queryFn: async () => {
            const command = await makeCommand(node.id, way, extras, from, plain, aside, fresh.current);
            if (fresh.current) setRenewed(true);
            fresh.current = false;
            return command;
        },
        enabled: !done,
        placeholderData: keepPreviousData,
        staleTime: Number.POSITIVE_INFINITY,
        gcTime: 0,
        retry: false,
        refetchOnWindowFocus: false,
    });
    const until = data && data.left !== null ? dataUpdatedAt + data.left * 1000 : null;
    const [over, setOver] = useState(false);
    useEffect(() => {
        setOver(false);
        if (until === null) return;
        const timer = setTimeout(() => setOver(true), Math.max(0, until - Date.now()));
        return () => clearTimeout(timer);
    }, [until]);
    const renew = () => {
        fresh.current = true;
        void refetch();
    };
    const choose = (extra: Extra) => (on: boolean) => setExtras(on ? [...extras, extra].sort() : extras.filter((other) => other !== extra));
    const waitsForYes = data?.plain === true && !plain;
    const ready = data && !waitsForYes && !over && !isPlaceholderData && !isFetching && !error;

    return (
        <Dialog open onClose={onClose} title={t(`${way}_title`, { name: node.name })} description={t('command_about')}>
            <div dir={dir} className='node-dialog node-install node:grid node:gap-4 node:text-start'>
                {connect ? (
                    <section className='node-before node:grid node:gap-1.5 node:text-sm'>
                        <h3 className='node:font-semibold'>{t('before')}</h3>
                        <p>{t('before_what')}</p>
                        <p>{t('before_root')}</p>
                        <p>{t('before_service')}</p>
                        <p>{t('before_needs')}</p>
                    </section>
                ) : (
                    <p className='node-before node:text-sm'>{t('update_about')}</p>
                )}
                {way === 'ports' && before?.closed && before.closed.length > 0 && <p className='node-opens node:text-sm'>{t('ports_open', { ports: some(before.closed) })}</p>}
                {way !== 'ports' && (
                    <>
                        <Switch controlPosition='end' label={t('with_restic')} description={t('with_restic_about')} checked={extras.includes('restic')} disabled={done} onChange={choose('restic')} />
                        <Switch controlPosition='end' label={t('with_caddy')} description={t('with_caddy_about')} checked={extras.includes('caddy')} disabled={done} onChange={choose('caddy')} />
                    </>
                )}
                {way !== 'update' && (before?.info ? lacksPorts(before.info) : connect) && <Switch controlPosition='end' label={t('aside')} description={t('aside_about')} checked={aside} disabled={done} onChange={setAside} />}
                {connect && (
                    <div className='node:grid node:gap-1.5'>
                        <Label htmlFor='node-only-from'>{t('only_from')}</Label>
                        <Input id='node-only-from' aria-describedby='node-only-from-about' dir='ltr' maxLength={200} spellCheck={false} autoComplete='off' placeholder='203.0.113.7' disabled={done} onBlur={(event) => setFrom(event.target.value.trim())} onKeyDown={(event) => event.key === 'Enter' && setFrom(event.currentTarget.value.trim())} />
                        <p id='node-only-from-about' className='node:text-sm node:text-muted-foreground'>{t('only_from_about')}</p>
                    </div>
                )}
                {error && !done ? (
                    <div role='alert' className='node:grid node:justify-items-start node:gap-3 node:text-sm'>
                        {problem(error)}
                        <Button size='small' isSecondary isLoading={isFetching} onClick={() => refetch()}>{t('again')}</Button>
                    </div>
                ) : data ? (
                    <>
                        <p className='node-trust node:text-sm node:text-muted-foreground'>{t(signed ? 'trust_signed' : 'trust')}</p>
                        {signed && way === 'update' && <Command text='sudo /usr/local/lib/byteprint-node/byteprint-node update' />}
                        {data.plain && (
                            <>
                                <Alert type='warning'>{t('plain')}</Alert>
                                <Switch controlPosition='end' label={t('plain_yes')} checked={plain} disabled={done} onChange={setPlain} />
                            </>
                        )}
                        {!waitsForYes && <Command text={data.command} waits={!ready && !done} />}
                        {renewed && !done && !over && <p role='status' className='node-renewed node:text-sm'>{t('renewed')}</p>}
                        <div className='node:flex node:flex-wrap node:items-center node:justify-between node:gap-3'>
                            {!waitsForYes && (
                                <p role='status' className='node-waits node:flex node:min-w-0 node:flex-1 node:basis-56 node:items-center node:gap-2 node:text-sm node:text-muted-foreground'>
                                    <span aria-hidden className={`node:size-2 node:shrink-0 node:rounded-full ${done ? 'node:bg-success' : over ? 'node:bg-destructive' : 'node:bg-muted-foreground node:motion-safe:animate-pulse'}`} />
                                    {done ? t('answers') : over ? t('ran_out') : until ? t('waits_until', { time: clock(until, language) }) : t('waits')}
                                </p>
                            )}
                            {connect && !done && <Button size='small' isSecondary={!over} isLoading={isFetching && fresh.current} onClick={renew}>{t('new_command')}</Button>}
                        </div>
                    </>
                ) : (
                    <Spinner centered />
                )}
            </div>
            <Dialog.Footer>
                <Button isSecondary={!done} onClick={onClose}>{t('close')}</Button>
                {ready && !done && (
                    <CopyOnClick text={data.command}>
                        <Button>{t('copy')}</Button>
                    </CopyOnClick>
                )}
            </Dialog.Footer>
        </Dialog>
    );
}
