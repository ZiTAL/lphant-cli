using System.Collections;
using System.Collections.Specialized;
using eLePhant.Types;

namespace eLePhant.eDonkey;

internal class CFileFound
{
	public string Hash;

	public string Name;

	public uint Size;

	public uint Avaibility;

	public string Codec;

	public uint BitRate;

	public string Length;

	public bool Complete;

	public uint nComplete;

	public Hashtable Sources;

	public Constants.SearchResultState ResultState;

	public StringCollection OtherNames;

	public CFileFound(string in_Hash, string in_Name, uint in_Size, uint in_Avaibility, string in_codec, string in_length, uint in_bitrate, uint in_complete, uint in_ip, ushort in_port)
	{
		Hash = in_Hash;
		Name = in_Name;
		Size = in_Size;
		Avaibility = in_Avaibility;
		Codec = in_codec;
		BitRate = in_bitrate;
		Length = in_length;
		Complete = in_complete != 0;
		nComplete = in_complete;
		OtherNames = new StringCollection();
		OtherNames.Add(Name);
		CElement cElement = CKernel.FilesList[CKernel.StringToHash(in_Hash)];
		if (cElement == null)
		{
			ResultState = Constants.SearchResultState.New;
		}
		else if (cElement.File.FileStatus == Protocol.FileState.Complete)
		{
			ResultState = Constants.SearchResultState.AlreadyDownloaded;
		}
		else
		{
			ResultState = Constants.SearchResultState.AlreadyDownloading;
		}
		if (in_ip > 16777216 && in_port > 0 && in_port < ushort.MaxValue)
		{
			Sources = new Hashtable();
			Sources.Add(in_ip, in_port);
			if (cElement != null && cElement.File.FileStatus == Protocol.FileState.Ready)
			{
				CKernel.ClientsList.AddClientToFile(in_ip, in_port, 0u, 0, cElement.File.FileHash);
			}
		}
	}

	public void UpdateFile(uint in_Avaibility, string in_Name, string in_codec, string in_length, uint in_bitrate, uint in_complete, uint in_ip, ushort in_port)
	{
		Avaibility += in_Avaibility;
		Complete = Complete || in_complete != 0;
		nComplete += in_complete;
		if (!OtherNames.Contains(in_Name))
		{
			OtherNames.Add(in_Name);
		}
		if ((Length == null || Length.Length == 0) && in_length.Length > 0)
		{
			Length = in_length;
		}
		if (Codec.Length == 0 && in_codec.Length > 0)
		{
			Codec = in_codec;
		}
		if (BitRate == 0 && in_bitrate != 0)
		{
			BitRate = in_bitrate;
		}
		if (in_ip > 16777216 && in_port > 0 && in_port < ushort.MaxValue)
		{
			if (Sources == null)
			{
				Sources = new Hashtable();
			}
			if (!Sources.Contains(in_ip))
			{
				Sources.Add(in_ip, in_port);
			}
			CElement cElement = CKernel.FilesList[CKernel.StringToHash(Hash)];
			if (cElement != null && cElement.File.FileStatus == Protocol.FileState.Ready)
			{
				CKernel.ClientsList.AddClientToFile(in_ip, in_port, 0u, 0, cElement.File.FileHash);
			}
		}
	}

	public void AddSourcesToFile()
	{
		if (Sources == null || Sources.Count == 0)
		{
			return;
		}
		CElement cElement = CKernel.FilesList[CKernel.StringToHash(Hash)];
		if (cElement == null || cElement.File.FileStatus != 0)
		{
			return;
		}
		stDatosFuente[] array = new stDatosFuente[Sources.Count];
		int num = 0;
		foreach (object key in Sources.Keys)
		{
			uint num2 = (uint)key;
			array[num].IP = num2;
			array[num].Port = (ushort)Sources[num2];
			num++;
		}
		CKernel.ClientsList.AddClientsToFile(array, CKernel.StringToHash(Hash));
	}

	public string ToLink()
	{
		return "ed2k://|file|" + Name + "|" + Size + "|" + Hash + "|/";
	}
}
