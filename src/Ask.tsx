import { Button, Dialog } from '@pterodactyl/sdk';
import type { ReactNode } from 'react';
import { useWords } from './words';

interface Props {
    title: string;
    confirm: string;
    pending: boolean;
    /** Why it did not work. Said here and not outside, so that nobody misses it. */
    failed: string;
    onClose: () => void;
    onConfirm: () => void;
    children: ReactNode;
}

/** A question before something is gone. */
export default function Ask({ title, confirm, pending, failed, onClose, onConfirm, children }: Props) {
    const { t, dir } = useWords();
    return (
        <Dialog open onClose={pending ? () => {} : onClose} title={title}>
            <div dir={dir} className='node-dialog node:grid node:gap-3 node:text-start node:text-sm'>
                {children}
                {failed && <p role='alert' className='node-failed'>{failed}</p>}
            </div>
            <Dialog.Footer>
                <Button isSecondary disabled={pending} onClick={onClose}>{t('cancel')}</Button>
                <Button color='red' isLoading={pending} onClick={onConfirm}>{confirm}</Button>
            </Dialog.Footer>
        </Dialog>
    );
}
