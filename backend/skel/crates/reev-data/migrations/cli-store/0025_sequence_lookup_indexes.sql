
      create index if not exists message_session_sequence_idx
        on message(session_id, sequence);

      create index if not exists part_message_sequence_idx
        on part(message_id, sequence);
