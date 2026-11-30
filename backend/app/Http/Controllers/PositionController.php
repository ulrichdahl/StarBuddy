<?php

namespace App\Http\Controllers;

use Illuminate\Http\Request;
use Illuminate\Support\Facades\Cache;
use Illuminate\Support\Facades\DB;

/**
 * POST /api/positions, from the desktop client's beacon window while its
 * player shares their position: where they are in their zone, given back
 * with the main-org mates in the same shard and zone, for the radar.
 *
 * The client asks every few seconds, and every second while a mate is near
 * (the answer has mates). Positions live only in the cache, for a few
 * seconds: no history is kept. DELETE stops sharing at once.
 */
class PositionController extends Controller
{
    /** A position older than this is not shown. */
    public const FRESH_SECONDS = 10;

    public function store(Request $request)
    {
        $data = $request->validate([
            'shard' => ['required', 'string', 'max:128'],
            'zone' => ['required', 'string', 'max:128'],
            'pos' => ['required', 'array', 'size:3'],
            'pos.*' => ['required', 'numeric'],
            'life' => ['nullable', 'string', 'in:alive,downed,dead'],
        ]);
        $me = $request->user();
        $at = now()->getTimestampMs();
        Cache::put(self::key($me->id), [
            'shard' => $data['shard'],
            'zone' => $data['zone'],
            'pos' => array_map('floatval', $data['pos']),
            'life' => $data['life'] ?? null,
            'at' => $at,
        ], self::FRESH_SECONDS);

        $mainOrg = $me->ensureMainOrg();
        $ids = $mainOrg
            ? DB::table('org_members')->where('org_id', $mainOrg)->where('status', 'active')->where('user_id', '!=', $me->id)->pluck('user_id')->all()
            : [];
        $handles = DB::table('users')->whereIn('id', $ids)->pluck('handle', 'id');
        $mates = [];
        foreach ($ids as $id) {
            $p = Cache::get(self::key($id));
            if (! $p || $p['shard'] !== $data['shard'] || $p['zone'] !== $data['zone']) {
                continue;
            }
            $age = max(0, ($at - $p['at']) / 1000);
            if ($age > self::FRESH_SECONDS) {
                continue;
            }
            $mates[] = ['id' => $id, 'handle' => $handles[$id] ?? null, 'pos' => $p['pos'], 'life' => $p['life'], 'age' => round($age, 1)];
        }

        return response()->json(['mates' => $mates]);
    }

    public function destroy(Request $request)
    {
        Cache::forget(self::key($request->user()->id));

        return response()->noContent();
    }

    private static function key(int $userId): string
    {
        return "position:{$userId}";
    }
}
