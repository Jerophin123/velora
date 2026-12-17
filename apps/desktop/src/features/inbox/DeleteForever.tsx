import { Trash2 } from 'lucide-react';
import { useState } from 'react';
import { Confirm } from '@/components/ui/Confirm';
import { IconButton } from '@/components/ui/IconButton';
import type { Actions } from '@/features/mail/useActions';
import { plural } from '@/lib/utilities/format';

/** Replaces "Move to trash" for messages that are already there. */
export function DeleteForever({ ids, actions }: { ids: string[]; actions: Actions }) {
  const [asking, setAsking] = useState(false);
  return (
    <>
      <IconButton icon={Trash2} label="Delete forever" onClick={() => setAsking(true)} />
      {asking && (
        <Confirm
          title={`Delete ${plural(ids.length, 'message')} forever?`}
          action="Delete forever"
          hold
          onClose={() => setAsking(false)}
          onConfirm={() => actions.deleteForever(ids)}
        >
          This also deletes {ids.length === 1 ? 'it' : 'them'} from the server. It cannot be undone.
        </Confirm>
      )}
    </>
  );
}
