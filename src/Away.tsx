import { Button, bytesToString, toast } from '@pterodactyl/sdk';
import { useMutation, useQueryClient } from '@tanstack/react-query';
import { useState } from 'react';
import Ask from './Ask';
import { clearAway, type Info, type NodeRow } from './api';
import { day, useWords } from './words';

/** Files that were moved out of servers and wait for somebody to decide. They count for no server, so the owner sees them here. */
export default function Away({ node, away }: { node: NodeRow; away: NonNullable<Info['away']> }) {
    const { t, problem, language } = useWords();
    const client = useQueryClient();
    const [asking, setAsking] = useState(false);
    const clear = useMutation({
        mutationFn: () => clearAway(node.id),
        onSuccess: () => {
            toast.success(t('cleared'));
            setAsking(false);
            void client.invalidateQueries({ queryKey: ['node'] });
        },
        // Not after a failure: a node that does not answer has no such line, and this window would go away with it.
    });
    const old = { date: day(Date.now() - away.days * 86_400_000, language), files: away.old_files, size: bytesToString(away.old_bytes) };

    return (
        <div className='node-away node:mt-4 node:flex node:flex-wrap node:items-center node:justify-between node:gap-3 node:border-t node:border-border node:pt-4 node:text-sm'>
            <div className='node:grid node:max-w-prose node:gap-1'>
                <p>{t('away', { files: away.files, size: bytesToString(away.bytes) })}</p>
                {away.old_files > 0 && <p className='node:text-muted-foreground'>{t('away_old', old)}</p>}
            </div>
            {away.old_files > 0 && <Button size='small' isSecondary onClick={() => setAsking(true)}>{t('clear')}</Button>}
            {asking && (
                <Ask title={t('clear_ask')} confirm={t('clear')} pending={clear.isPending} failed={clear.error ? problem(clear.error) : ''} onClose={() => { setAsking(false); clear.reset(); }} onConfirm={() => clear.mutate()}>
                    <p>{t('clear_about', { ...old, name: node.name })}</p>
                </Ask>
            )}
        </div>
    );
}
