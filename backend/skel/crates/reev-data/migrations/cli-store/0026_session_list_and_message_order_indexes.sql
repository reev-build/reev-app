
      create index if not exists session_directory_list_idx
        on session(directory, task_type, time_updated desc, id desc);

      create index if not exists message_session_order_idx
        on message(session_id, (sequence is null), sequence, time_created);

      create index if not exists part_session_order_idx
        on part(session_id, message_id, (sequence is null), sequence, time_created, id);
