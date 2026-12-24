import { Button, Card, DropdownMenu, DropdownMenuItem, Empty, EmptyDescription, EmptyTitle, PageContentBlock, PageHeading, Spinner } from '@pterodactyl/sdk';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { Ellipsis } from 'lucide-react';
import { useState } from 'react';
import { type All, cut, getNodes, getState, lacksPorts, type NodeRow, type State, type Way } from './api';
import Ask from './Ask';
import Away from './Away';
import Command from './Command';
import Install from './Install';
import Jobs from './Jobs';
import { listed, some, useWords } from './words';

const dots: Record<State['state'] | 'asking', string> = {
    asking: 'node:motion-safe:animate-pulse node:bg-muted-foreground',
    missing: 'node:bg-muted-foreground',
    fine: 'node:bg-success',
    behind: 'node:bg-warning',
    old: 'node:bg-warning',
    clock: 'node:bg-destructive',
    refused: 'node:bg-destructive',
    silent: 'node:bg-destructive',
};

export default function Nodes() {
    const { t, problem, dir, ready, lost, language } = useWords();
    const { data, error, refetch, isFetching } = useQuery({ queryKey: ['node', 'all'], queryFn: getNodes });

    if (lost)
        return (
            <div dir={dir} className='node-root node:grid node:justify-items-center node:gap-3 node:p-8 node:text-sm'>
                <p role='alert'>{lost.text}</p>
                <Button size='small' isSecondary isLoading={lost.busy} onClick={lost.retry}>{lost.again}</Button>
            </div>
        );
    if (!ready) return <Spinner centered />;
    return (
        <PageContentBlock title={t('title')}>
            <div dir={dir} className='node-root'>
                <PageHeading title={t('title')} description={t('about')} />
                {data && <p className='node-users node:mb-4 node:max-w-prose node:text-sm node:text-muted-foreground'>{data.users.length > 0 ? t('users', { names: listed(data.users, language) }) : t('users_none')}</p>}
                {data ? (
                    data.nodes.length > 0 ? (
                        <ul className='node-list node:grid node:gap-4'>
                            {data.nodes.map((node) => (
                                <Row key={node.id} node={node} all={data} />
                            ))}
                        </ul>
                    ) : (
                        <Empty className='node-none'>
                            <EmptyTitle>{t('none')}</EmptyTitle>
                            <EmptyDescription>{t('none_about')}</EmptyDescription>
                        </Empty>
                    )
                ) : error ? (
                    <Card className='node-problem'>
                        <p role='alert' className='node:mb-3 node:text-sm'>{problem(error)}</p>
                        <Button size='small' isSecondary isLoading={isFetching} onClick={() => refetch()}>{t('again')}</Button>
                    </Card>
                ) : (
                    <Spinner centered />
                )}
            </div>
        </PageContentBlock>
    );
}

function Row({ node, all }: { node: NodeRow; all: All }) {
    const { t, problem, language } = useWords();
    const client = useQueryClient();
    const [open, setOpen] = useState<Way | 'cut' | null>(null);
    const [cutting, setCutting] = useState(false);
    const [failed, setFailed] = useState('');
    const { data, refetch, isFetching } = useQuery({
        queryKey: ['node', 'state', node.id],
        queryFn: () => getState(node.id),
        // While somebody pastes the command on the machine, the page waits for it to answer.
        refetchInterval: open !== null && open !== 'cut' ? 4000 : 60000,
        retry: false,
    });
    const state = data?.state ?? 'asking';
    // Nobody has to open ports for parts that do nothing here.
    const closed = data?.info?.can.proxy || data?.info?.can.motd ? (data.closed ?? []) : [];
    const forget = async () => {
        setCutting(true);
        setFailed('');
        try {
            await cut(node.id);
            await client.invalidateQueries({ queryKey: ['node'] });
            setOpen(null);
        } catch (error) {
            setFailed(problem(error));
        } finally {
            setCutting(false);
        }
    };

    return (
        <li className='node:min-w-0'>
            <Card className='node-machine'>
                <div className='node:flex node:flex-wrap node:items-center node:gap-x-4 node:gap-y-3'>
                    <div className='node:min-w-0 node:flex-1 node:basis-24'>
                        <h2 className='node-name node:text-base node:font-semibold node:wrap-anywhere'><bdi>{node.name}</bdi></h2>
                        <p className='node:text-sm node:wrap-anywhere node:text-muted-foreground'>
                            <bdi>{node.address}</bdi>
                        </p>
                    </div>
                    <p role='status' className='node-state node:flex node:items-center node:gap-2 node:text-sm'>
                        <span aria-hidden className={`node:size-2 node:shrink-0 node:rounded-full ${dots[state]}`} />
                        {t(`state.${state}`)}
                        {data?.info && <span className='node:tabular-nums node:text-muted-foreground'>{data.info.version}</span>}
                    </p>
                    <div className='node:flex node:items-center node:gap-2'>
                        {state === 'missing' && <Button size='small' onClick={() => setOpen('connect')}>{t('connect')}</Button>}
                        {(state === 'behind' || state === 'old') && <Button size='small' onClick={() => setOpen('update')}>{t('update')}</Button>}
                        {(state === 'silent' || state === 'clock') && <Button size='small' isSecondary isLoading={isFetching} onClick={() => refetch()}>{t('again')}</Button>}
                        {state === 'refused' && <Button size='small' onClick={() => setOpen('connect')}>{t('connect_again')}</Button>}
                        {node.made && (
                            <DropdownMenu
                                triggerClassName='node:grid node:size-10 node:place-items-center node:rounded-md node:text-muted-foreground node:transition-colors node:hover:bg-accent node:hover:text-foreground'
                                triggerContent={<><Ellipsis aria-hidden className='node:size-5' /><span className='node:sr-only'>{t('more', { name: node.name })}</span></>}
                            >
                                <DropdownMenuItem onClick={() => setOpen('update')}>{t('update_or_add')}</DropdownMenuItem>
                                {(closed.length > 0 || lacksPorts(data?.info)) && <DropdownMenuItem onClick={() => setOpen('ports')}>{t('ports')}</DropdownMenuItem>}
                                <DropdownMenuItem onClick={() => setOpen('connect')}>{t('connect_again')}</DropdownMenuItem>
                                <DropdownMenuItem danger onClick={() => setOpen('cut')}>{t('cut')}</DropdownMenuItem>
                            </DropdownMenu>
                        )}
                    </div>
                </div>
                {state === 'missing' && <p className='node:mt-3 node:max-w-prose node:text-sm node:text-muted-foreground'>{t('missing_about')}</p>}
                {state === 'silent' && <p className='node:mt-3 node:max-w-prose node:text-sm'>{data?.message} {t('silent_about', { port: data?.port ?? 8446 })}</p>}
                {(state === 'behind' || state === 'old') && <p className='node:mt-3 node:text-sm node:text-muted-foreground'>{t('behind_about', { version: all.newest })}</p>}
                {state === 'clock' && <p className='node:mt-3 node:max-w-prose node:text-sm'>{t('clock_about')}</p>}
                {state === 'refused' && <p className='node:mt-3 node:max-w-prose node:text-sm'>{t('refused_about')}</p>}
                {data?.info && data.message && <p role='alert' className='node-failed node:mt-3 node:max-w-prose node:text-sm'>{data.message}</p>}
                {data?.info && !data.info.sandbox && <p className='node:mt-3 node:max-w-prose node:text-sm'>{t('no_sandbox')}</p>}
                {closed.length > 0 && (
                    <div className='node-closed node:mt-3 node:flex node:flex-wrap node:items-center node:justify-between node:gap-3 node:text-sm'>
                        <p className='node:max-w-prose node:min-w-0 node:flex-1 node:basis-56'>{t('ports_closed', { ports: some(closed) })}</p>
                        <Button size='small' isSecondary onClick={() => setOpen('ports')}>{t('ports')}</Button>
                    </div>
                )}
                {data?.info && <Jobs node={node} info={data.info} />}
                {data?.info?.away && data.info.away.files > 0 && <Away node={node} away={data.info.away} />}
            </Card>
            {open !== null && open !== 'cut' && <Install node={node} way={open} signed={all.signed} state={data} onClose={() => { setOpen(null); void client.invalidateQueries({ queryKey: ['node'] }); }} />}
            {open === 'cut' && (
                <Ask title={t('cut_ask', { name: node.name })} confirm={t('cut')} pending={cutting} failed={failed} onClose={() => { setOpen(null); setFailed(''); }} onConfirm={forget}>
                    <p className='node-stops'>{all.users.length > 0 ? t('cut_stops', { names: listed(all.users, language) }) : t('users_none')}</p>
                    <p>{t('cut_about')}</p>
                    <p>{t('cut_remove')}</p>
                    <Command text={all.remove} />
                </Ask>
            )}
        </li>
    );
}
