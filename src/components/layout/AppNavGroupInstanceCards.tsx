import { useTranslation } from 'react-i18next';

import { EntityAvatar } from '@/components/EntityAvatar';
import type { GroupInstanceRecord } from '@/domain/entities/group';
import {
    groupInstanceGroupId,
    groupInstanceLocation,
    groupInstanceOccupancy,
    isOpenGroupInstance
} from '@/domain/instances/groupInstanceFacts';
import { convertFileUrlToImageUrl } from '@/services/entityMediaService';
import { openGroupDialog } from '@/services/dialogService';
import { normalizeString } from '@/shared/utils/string';
import { usePreferencesStore } from '@/state/preferencesStore';
import { useRuntimeStore } from '@/state/runtimeStore';
import {
    SidebarGroup,
    SidebarGroupContent,
    SidebarGroupLabel,
    SidebarMenu,
    SidebarMenuButton,
    SidebarMenuItem
} from '@/ui/shadcn/sidebar';

import { navMenuLucideClassName } from './app-nav-menu/AppNavMenuIcons';

const EMPTY_INSTANCES: GroupInstanceRecord[] = [];
const MAX_VISIBLE_INSTANCES = 8;

function resolveGroupName(instance: GroupInstanceRecord, groupId: string) {
    return (
        normalizeString(instance.group?.name) ||
        normalizeString(instance.groupName) ||
        normalizeString(instance.name) ||
        groupId
    );
}

function resolveGroupIconUrl(instance: GroupInstanceRecord) {
    return (
        normalizeString(instance.group?.iconUrl) ||
        normalizeString(instance.group?.icon) ||
        normalizeString(instance.groupIconUrl) ||
        normalizeString(instance.groupIcon) ||
        normalizeString(instance.group?.thumbnailUrl)
    );
}

function isAgeGatedInstance(instance: GroupInstanceRecord): boolean {
    return (
        instance.ageGate === true ||
        groupInstanceLocation(instance).includes('~ageGate')
    );
}

export function AppNavGroupInstanceCards({
    isCollapsed
}: {
    isCollapsed: boolean;
}) {
    const { t } = useTranslation();
    const preferencesHydrated = usePreferencesStore(
        (state) => state.preferencesHydrated
    );
    const showGroupInstanceCardsPreference = usePreferencesStore(
        (state) => state.sidebarShowGroupInstances
    );
    const hideEmptyGroupInstancesPreference = usePreferencesStore(
        (state) => state.sidebarHideEmptyGroupInstances
    );
    const ageGatedVisiblePreference = usePreferencesStore(
        (state) => state.isAgeGatedInstancesVisible
    );
    const currentUserId = useRuntimeStore((state) => state.auth.currentUserId);
    const currentEndpoint = useRuntimeStore(
        (state) => state.auth.currentUserEndpoint
    );
    const groupInstancesState = useRuntimeStore(
        (state) => state.groupInstances
    );

    if (!preferencesHydrated || !showGroupInstanceCardsPreference) {
        return null;
    }
    if (isCollapsed) {
        return null;
    }

    const scoped =
        groupInstancesState.userId === currentUserId &&
        groupInstancesState.endpoint === currentEndpoint
            ? groupInstancesState.instances || EMPTY_INSTANCES
            : EMPTY_INSTANCES;

    const hideEmpty = hideEmptyGroupInstancesPreference;
    const showAgeGated = ageGatedVisiblePreference;

    const visible = scoped
        .filter((instance) => {
            if (!isOpenGroupInstance(instance)) {
                return false;
            }
            if (!showAgeGated && isAgeGatedInstance(instance)) {
                return false;
            }
            if (hideEmpty) {
                const { userCount } = groupInstanceOccupancy(instance);
                if (!userCount || userCount <= 0) {
                    return false;
                }
            }
            return true;
        })
        .slice(0, MAX_VISIBLE_INSTANCES);

    if (!visible.length) {
        return null;
    }

    return (
        <SidebarGroup className="px-2 pt-1">
            <SidebarGroupLabel>
                {t('side_panel.group_instances')}
            </SidebarGroupLabel>
            <SidebarGroupContent>
                <SidebarMenu>
                    {visible.map((instance, index) => {
                        const groupId = groupInstanceGroupId(instance);
                        const { userCount } = groupInstanceOccupancy(instance);
                        const worldName =
                            normalizeString(instance.world?.name) ||
                            normalizeString(instance.worldName) ||
                            groupInstanceLocation(instance);
                        return (
                            <SidebarMenuItem
                                key={`${groupInstanceLocation(instance)}:${groupId}:${index}`}
                            >
                                <SidebarMenuButton
                                    type="button"
                                    tooltip={worldName}
                                    className="h-auto items-start gap-2 py-1.5"
                                    onClick={() => openGroupDialog({ groupId })}
                                >
                                    <EntityAvatar
                                        kind="group"
                                        imageUrl={convertFileUrlToImageUrl(
                                            resolveGroupIconUrl(instance),
                                            128
                                        )}
                                    />
                                    <span className="flex min-w-0 flex-col items-start text-left">
                                        <span className="w-full truncate text-xs font-medium">
                                            {worldName}
                                        </span>
                                        <span
                                            className={`w-full truncate text-[11px] opacity-70 ${navMenuLucideClassName}`}
                                        >
                                            {userCount === null
                                                ? resolveGroupName(
                                                      instance,
                                                      groupId
                                                  )
                                                : t(
                                                      'side_panel.group_instances_count',
                                                      {
                                                          count: userCount,
                                                          defaultValue:
                                                              '{{count}} active instances'
                                                      }
                                                  )}
                                        </span>
                                    </span>
                                </SidebarMenuButton>
                            </SidebarMenuItem>
                        );
                    })}
                </SidebarMenu>
            </SidebarGroupContent>
        </SidebarGroup>
    );
}
