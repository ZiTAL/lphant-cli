namespace eLePhant.Types;

public class Constants
{
	public enum Log : byte
	{
		Version = 3,
		Verbose = 2,
		Info = 1,
		Notify = 0
	}

	public enum AllowViewShared : byte
	{
		All = 2,
		Friends = 1,
		Nobody = 0
	}

	public enum FileType : byte
	{
		Unknow,
		Avi,
		Ogm,
		Mp3,
		Zip
	}

	public enum Priority : byte
	{
		VeryLow = 4,
		Low = 0,
		Normal = 1,
		High = 2,
		VeryHigh = 3,
		Auto = 5
	}

	public enum ServerPriority : byte
	{
		Low = 2,
		High = 1,
		Normal = 0
	}

	public enum Avi : byte
	{
		Size,
		VFps,
		Length,
		Width,
		Height,
		VCodec,
		VBitrate,
		ACodec,
		AChannel,
		ABitrate,
		ASampleRate
	}

	public enum SearchResultState : byte
	{
		New,
		AlreadyDownloading,
		AlreadyDownloaded
	}

	public enum FriendLevel : byte
	{
		NoFriend,
		Friend,
		FriendSlot
	}
}
