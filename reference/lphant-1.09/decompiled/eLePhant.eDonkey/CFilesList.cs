using System;
using System.Collections;
using System.IO;
using System.Threading;
using eLePhant.Types;

namespace eLePhant.eDonkey;

internal class CFilesList
{
	private ArrayList m_FileList;

	private float m_GlobalDownSpeed;

	private uint m_TotalSources;

	private Hashtable m_KnownMetList;

	private Thread m_FileListThread;

	private CHash m_EdonkeyHash;

	private int m_relayAdjust;

	private int m_OSigInterval;

	private bool m_IncompleteLoaded;

	public CElement this[byte[] key]
	{
		get
		{
			try
			{
				CElement result = null;
				lock (m_FileList.SyncRoot)
				{
					foreach (CElement file in m_FileList)
					{
						if (CKernel.SameHash(ref key, ref file.File.FileHash))
						{
							result = file;
							break;
						}
					}
				}
				return result;
			}
			catch
			{
				return null;
			}
		}
	}

	public CElement this[int index] => (CElement)m_FileList[index];

	public int Count => m_FileList.Count;

	public ArrayList Values => m_FileList;

	public float GlobalDownSpeed => m_GlobalDownSpeed;

	public uint TotalSources => m_TotalSources;

	public CFilesList()
	{
		m_relayAdjust = 5;
		m_FileList = ArrayList.Synchronized(new ArrayList());
		m_FileListThread = new Thread(m_ProcessFiles);
		m_FileListThread.Name = "FilesThread";
		m_FileListThread.Start();
		m_IncompleteLoaded = false;
		m_OSigInterval = 0;
	}

	public bool SaveList(string filefullpath)
	{
		int num = 0;
		if (filefullpath.Length == 0)
		{
			filefullpath = Path.Combine(CKernel.DllDirectory, "known.met");
		}
		if (m_KnownMetList == null || (m_KnownMetList != null && m_KnownMetList.Count == 0))
		{
			m_LoadKnownFiles("", showErrorMessage: false);
		}
		FileStream fileStream;
		try
		{
			fileStream = File.Open(filefullpath, FileMode.Create, FileAccess.Write, FileShare.None);
		}
		catch
		{
			return false;
		}
		BinaryWriter binaryWriter = new BinaryWriter(fileStream);
		binaryWriter.Write((byte)14);
		binaryWriter.Write(Count);
		if (m_KnownMetList != null)
		{
			foreach (CKnownFileAttributes value in m_KnownMetList.Values)
			{
				if (value.FileHash != null && this[value.FileHash] == null)
				{
					num++;
					binaryWriter.Write((uint)((value.Date.Ticks - 621355968000000000L) / 10000000));
					binaryWriter.Write(value.FileHash);
					binaryWriter.Write((ushort)value.HashSet.Count);
					for (int i = 0; i != value.HashSet.Count; i++)
					{
						binaryWriter.Write((byte[])value.HashSet[i]);
					}
					uint num2 = 4u;
					if (value.Rating > 0)
					{
						num2++;
					}
					if (value.Comment != null && value.Comment != "")
					{
						num2++;
					}
					binaryWriter.Write(num2);
					new ParameterWriter(1, value.FileName, binaryWriter);
					new ParameterWriter(2, value.Size, binaryWriter);
					new ParameterWriter(19, (uint)value.Priority, binaryWriter);
					new ParameterWriter(22, 0u, binaryWriter);
					if (value.Rating > 0)
					{
						new ParameterWriter(81, value.Rating, binaryWriter);
					}
					if (value.Comment != null && value.Comment != "")
					{
						new ParameterWriter(80, value.Comment, binaryWriter);
					}
				}
			}
			m_KnownMetList.Clear();
		}
		foreach (CElement value2 in Values)
		{
			if (value2.File.FileHash != null && value2.File.Completed)
			{
				num++;
				binaryWriter.Write((uint)((value2.File.FileDate.Ticks - 621355968000000000L) / 10000000));
				binaryWriter.Write(value2.File.FileHash);
				binaryWriter.Write((ushort)value2.File.HashSet.Count);
				for (int j = 0; j != value2.File.HashSet.Count; j++)
				{
					binaryWriter.Write((byte[])value2.File.HashSet[j]);
				}
				uint num3 = 4u;
				if (value2.File.Rating > 0)
				{
					num3++;
				}
				if (value2.File.Comment != null && value2.File.Comment != "")
				{
					num3++;
				}
				binaryWriter.Write(num3);
				new ParameterWriter(1, value2.File.FileName, binaryWriter);
				new ParameterWriter(2, value2.File.FileSize, binaryWriter);
				new ParameterWriter(19, (uint)value2.File.UpPriority, binaryWriter);
				new ParameterWriter(22, 0u, binaryWriter);
				if (value2.File.Rating > 0)
				{
					new ParameterWriter(81, value2.File.Rating, binaryWriter);
				}
				if (value2.File.Comment != null && value2.File.Comment != "")
				{
					new ParameterWriter(80, value2.File.Comment, binaryWriter);
				}
			}
		}
		binaryWriter.Seek(1, SeekOrigin.Begin);
		binaryWriter.Write(num);
		binaryWriter.Close();
		fileStream.Close();
		return true;
	}

	private bool m_LoadKnownFiles(string filefullpath, bool showErrorMessage)
	{
		FileStream fileStream = null;
		BinaryReader binaryReader = null;
		if (filefullpath.Length == 0)
		{
			filefullpath = Path.Combine(CKernel.DllDirectory, "known.met");
		}
		try
		{
			fileStream = File.OpenRead(filefullpath);
			binaryReader = new BinaryReader(fileStream);
			if (!Enum.IsDefined(typeof(Protocol.KnownMet), binaryReader.ReadByte()))
			{
				binaryReader.Close();
				fileStream.Close();
				CLog.Log(Constants.Log.Notify, "KNWMET_INVALID");
				return false;
			}
			int num = binaryReader.ReadInt32();
			m_KnownMetList = new Hashtable(num);
			for (uint num2 = 0u; num2 != num; num2++)
			{
				CKnownFileAttributes cKnownFileAttributes = new CKnownFileAttributes();
				ref DateTime date = ref cKnownFileAttributes.Date;
				date = new DateTime((long)binaryReader.ReadUInt32() * 10000000L + 621355968000000000L);
				cKnownFileAttributes.FileHash = binaryReader.ReadBytes(16);
				ushort num3 = binaryReader.ReadUInt16();
				cKnownFileAttributes.HashSet = new ArrayList(num3);
				for (uint num4 = 0u; num4 != num3; num4++)
				{
					cKnownFileAttributes.HashSet.Add(binaryReader.ReadBytes(16));
				}
				uint num5 = binaryReader.ReadUInt32();
				for (uint num6 = 0u; num6 != num5; num6++)
				{
					CParameterReader cParameterReader = new CParameterReader(binaryReader);
					switch ((Protocol.FileTag)cParameterReader.id)
					{
					case Protocol.FileTag.Name:
						cKnownFileAttributes.FileName = cParameterReader.valorString;
						break;
					case Protocol.FileTag.Size:
						cKnownFileAttributes.Size = cParameterReader.valorNum;
						break;
					case Protocol.FileTag.Priority:
						cKnownFileAttributes.Priority = (Constants.Priority)cParameterReader.valorNum;
						break;
					case Protocol.FileTag.Permissions:
						cKnownFileAttributes.Permisions = (byte)cParameterReader.valorNum;
						break;
					case Protocol.FileTag.Comment:
						cKnownFileAttributes.Comment = cParameterReader.valorString;
						break;
					case Protocol.FileTag.Rating:
						cKnownFileAttributes.Rating = (byte)cParameterReader.valorNum;
						break;
					}
				}
				if (!m_KnownMetList.ContainsKey(cKnownFileAttributes.FileName + cKnownFileAttributes.Date.Ticks / 10000000))
				{
					m_KnownMetList.Add(cKnownFileAttributes.FileName + cKnownFileAttributes.Date.Ticks / 10000000, cKnownFileAttributes);
				}
			}
			binaryReader.Close();
			fileStream.Close();
			return true;
		}
		catch (Exception)
		{
			if (showErrorMessage)
			{
				CLog.Log(Constants.Log.Notify, "Can not load known.met, hashing shared files");
			}
			try
			{
				binaryReader?.Close();
				fileStream?.Close();
			}
			catch
			{
			}
			return false;
		}
	}

	private CKnownFileAttributes m_IsKnown(string name, DateTime date)
	{
		if (m_KnownMetList == null || m_KnownMetList.Count == 0)
		{
			return null;
		}
		CKnownFileAttributes cKnownFileAttributes = (CKnownFileAttributes)m_KnownMetList[name + date.Ticks / 10000000];
		if (cKnownFileAttributes != null)
		{
			return cKnownFileAttributes;
		}
		return null;
	}

	public void RemoveSharedFileIfNotExists(byte[] fileHash)
	{
		CElement cElement = this[fileHash];
		if (cElement == null || cElement.File == null || !cElement.File.Completed || File.Exists(cElement.File.CompleteName))
		{
			return;
		}
		m_FileList.Remove(cElement);
		ArrayList arrayList = null;
		foreach (CClient item in CKernel.Queue.List)
		{
			if (item.UploadElement == cElement)
			{
				if (arrayList == null)
				{
					arrayList = new ArrayList();
				}
				arrayList.Add(item);
			}
		}
		if (arrayList == null)
		{
			return;
		}
		foreach (CClient item2 in arrayList)
		{
			CKernel.Queue.List.Remove(item2);
			CKernel.ClientsList.IsClientNeeded(item2);
		}
	}

	private void m_ClearDeletedFiles()
	{
		ArrayList arrayList = null;
		string text = string.Join(":", CKernel.Preferences.GetStringArray("SharedFolders")) + ":";
		lock (m_FileList.SyncRoot)
		{
			foreach (CElement file in m_FileList)
			{
				string completeName = file.File.CompleteName;
				if (file.File.Completed && (!File.Exists(completeName) || text.IndexOf(Path.GetDirectoryName(completeName) + ":") == -1))
				{
					if (arrayList == null)
					{
						arrayList = new ArrayList();
					}
					arrayList.Add(file);
				}
			}
		}
		if (arrayList == null)
		{
			return;
		}
		foreach (CElement item in arrayList)
		{
			m_FileList.Remove(item);
			CKernel.RemovedSharedFile(item);
		}
	}

	private bool m_LoadFilesFromFolder(string folder)
	{
		if (!Directory.Exists(folder))
		{
			return false;
		}
		string[] files = Directory.GetFiles(folder);
		if (m_EdonkeyHash == null)
		{
			m_EdonkeyHash = new CHash();
		}
		string[] array = files;
		foreach (string text in array)
		{
			try
			{
				FileInfo fileInfo = new FileInfo(text);
				if (fileInfo.Length == 0 || (fileInfo.Attributes & (FileAttributes.Hidden | FileAttributes.System)) != 0)
				{
					continue;
				}
				goto IL_0060;
			}
			catch
			{
			}
			continue;
			IL_0060:
			DateTime date = File.GetLastWriteTime(text).ToUniversalTime();
			string fileName = Path.GetFileName(text);
			CKnownFileAttributes cKnownFileAttributes;
			if ((cKnownFileAttributes = m_IsKnown(fileName, date)) != null)
			{
				if (!m_Contains(cKnownFileAttributes.FileHash))
				{
					CElement cElement = new CElement();
					cElement.File = new CFile(cKnownFileAttributes.FileHash, cKnownFileAttributes.Date, folder, fileName, cKnownFileAttributes.Size, cKnownFileAttributes.Priority, cKnownFileAttributes.Permisions, cKnownFileAttributes.HashSet, cKnownFileAttributes.Comment, cKnownFileAttributes.Rating);
					cElement.SourcesList = null;
					cElement.Statistics = new CFileStatistics();
					m_FileList.Add(cElement);
					CKernel.NewSharedFile(cElement);
				}
			}
			else
			{
				m_EdonkeyHash.AddFile(text);
			}
		}
		return true;
	}

	private bool m_Contains(byte[] fileHash)
	{
		foreach (CElement file in m_FileList)
		{
			if (CKernel.SameHash(ref fileHash, ref file.File.FileHash))
			{
				return true;
			}
		}
		return false;
	}

	public void AddFile(string name, uint size, byte[] Hash, stDatosFuente[] sources)
	{
		CElement cElement;
		if (m_Contains(Hash))
		{
			CLog.Log(Constants.Log.Notify, "FIL_DUP", name);
			cElement = this[Hash];
		}
		else
		{
			CFile file = new CFile(Hash, name, size);
			cElement = new CElement();
			cElement.File = file;
			cElement.Statistics = new CFileStatistics();
			m_FileList.Add(cElement);
			CKernel.NewFile(cElement);
			CLog.Log(Constants.Log.Notify, "FIL_ADDED", name);
		}
		if (cElement.SourcesList == null && (cElement.File.FileStatus == Protocol.FileState.Ready || cElement.File.FileStatus == Protocol.FileState.Completing))
		{
			CSourcesList sourcesList = new CSourcesList(cElement);
			cElement.SourcesList = sourcesList;
			if (CKernel.ServersList.ActiveServer != null)
			{
				CKernel.ServersList.ActiveServer.RequestSources(cElement.File.FileHash, cElement.File.FileSize);
			}
		}
		if (cElement.SourcesList != null && (cElement.File.FileStatus == Protocol.FileState.Ready || cElement.File.FileStatus == Protocol.FileState.Completing) && sources != null)
		{
			CKernel.ClientsList.AddClientsToFile(sources, Hash);
		}
	}

	public void AddFile(string fichero, byte[] Hash, ArrayList HashSet)
	{
		FileInfo fileInfo = new FileInfo(fichero);
		CFile file = new CFile(Hash, File.GetLastWriteTime(fichero).ToUniversalTime(), Path.GetDirectoryName(fichero), Path.GetFileName(fichero), (uint)fileInfo.Length, Constants.Priority.Normal, 0, HashSet, "", 0);
		AddFile(file);
		SaveList("");
	}

	private void AddFile(CFile file)
	{
		if (!m_Contains(file.FileHash))
		{
			CElement cElement = new CElement();
			cElement.File = file;
			cElement.Statistics = new CFileStatistics();
			m_FileList.Add(cElement);
			if ((file.FileStatus == Protocol.FileState.Ready || cElement.File.FileStatus == Protocol.FileState.Completing) && !file.Completed)
			{
				cElement.SourcesList = new CSourcesList(cElement);
				cElement.Comments = new CedonkeyComments(cElement);
			}
			if (!file.Completed)
			{
				CKernel.NewFile(cElement);
			}
			else
			{
				CKernel.NewSharedFile(cElement);
			}
		}
		else
		{
			CLog.Log(Constants.Log.Notify, "FIL_DUP", CKernel.HashToString(file.FileHash));
			file = null;
		}
	}

	public void LoadEnded()
	{
		SaveList("");
		if (CKernel.ServersList.ActiveServer != null && m_IncompleteLoaded)
		{
			CKernel.ServersList.ActiveServer.PublishSharedFiles();
		}
	}

	private void m_LoadFilesFromFolderRecursive(string folder)
	{
		m_LoadFilesFromFolder(folder);
		string[] directories = Directory.GetDirectories(folder);
		for (int i = 0; i < directories.Length; i++)
		{
			m_LoadFilesFromFolderRecursive(directories[i]);
		}
	}

	public void LoadSharedFiles()
	{
		m_IncompleteLoaded = false;
		m_LoadKnownFiles("", showErrorMessage: true);
		LoadIncompletedFiles();
		if (CKernel.Preferences.GetStringArray("SharedFolders") != null)
		{
			string[] stringArray = CKernel.Preferences.GetStringArray("SharedFolders");
			foreach (string text in stringArray)
			{
				if (text[0] == '+')
				{
					string folder = text.Substring(1);
					m_LoadFilesFromFolderRecursive(folder);
				}
				else
				{
					m_LoadFilesFromFolder(text);
				}
			}
		}
		foreach (CCategory item in CKernel.CategoriesList.List)
		{
			if (item.Folder != null && item.Folder.Length > 0)
			{
				m_LoadFilesFromFolder(item.Folder);
			}
		}
		if (m_KnownMetList != null)
		{
			m_KnownMetList.Clear();
		}
		if (m_EdonkeyHash != null && m_EdonkeyHash.Files.Count > 0)
		{
			m_EdonkeyHash.DoHashes();
		}
		else
		{
			LoadEnded();
		}
		m_KnownMetList = null;
		m_IncompleteLoaded = true;
	}

	public void RefreshSharedList()
	{
		if (m_EdonkeyHash != null && m_EdonkeyHash.Hashing)
		{
			return;
		}
		m_ClearDeletedFiles();
		m_LoadKnownFiles("", showErrorMessage: true);
		string[] stringArray = CKernel.Preferences.GetStringArray("SharedFolders");
		foreach (string text in stringArray)
		{
			if (text[0] == '+')
			{
				string folder = text.Substring(1);
				m_LoadFilesFromFolderRecursive(folder);
			}
			else
			{
				m_LoadFilesFromFolder(text);
			}
		}
		if (m_KnownMetList != null)
		{
			m_KnownMetList.Clear();
		}
		if (m_EdonkeyHash != null && m_EdonkeyHash.Files.Count > 0)
		{
			m_EdonkeyHash.DoHashes();
		}
		else
		{
			LoadEnded();
		}
		m_KnownMetList = null;
		if (CKernel.ServersList.ActiveServer != null)
		{
			CKernel.ServersList.ActiveServer.AllFilesPublished = false;
		}
	}

	public void EmptyFileToSharedFile(CFile file)
	{
		CElement cElement = this[file.FileHash];
		if (cElement != null)
		{
			CKernel.NewSharedFile(cElement);
		}
		if (CKernel.ServersList.ActiveServer != null)
		{
			CKernel.ServersList.ActiveServer.PublishSharedFile(cElement);
		}
	}

	public void DeleteFile(string strFileHash)
	{
		CElement cElement = this[CKernel.StringToHash(strFileHash)];
		if (cElement != null && cElement.File.FileStatus == Protocol.FileState.Complete)
		{
			if (cElement.SourcesList != null)
			{
				m_StopFile(cElement);
			}
			if (cElement.Comments != null)
			{
				cElement.Comments.Element = null;
			}
			cElement.Comments = null;
			try
			{
				File.Delete(cElement.File.CompleteName);
			}
			catch
			{
			}
			cElement.File = null;
			m_FileList.Remove(cElement);
			cElement = null;
		}
	}

	public void LoadIncompletedFiles()
	{
		string[] stringArray = CKernel.Preferences.GetStringArray("TempFolders");
		foreach (string path in stringArray)
		{
			try
			{
				string[] files = Directory.GetFiles(path);
				string[] array = files;
				foreach (string path2 in array)
				{
					if (Path.GetExtension(path2).Equals(".part"))
					{
						CFile cFile = new CFile(Path.GetDirectoryName(path2), Path.GetFileName(path2));
						if (cFile.FileHash != null)
						{
							AddFile(cFile);
						}
					}
				}
			}
			catch (Exception)
			{
			}
		}
	}

	public void AddNewIncompleteFolder(string folder)
	{
		try
		{
			string[] files = Directory.GetFiles(folder);
			string[] array = files;
			foreach (string path in array)
			{
				if (Path.GetExtension(path).Equals(".part"))
				{
					CFile cFile = new CFile(Path.GetDirectoryName(path), Path.GetFileName(path));
					if (cFile.FileHash != null)
					{
						AddFile(cFile);
					}
				}
			}
		}
		catch (IOException)
		{
		}
	}

	public void RemoveIncompleteFolder(string folder)
	{
		ArrayList arrayList = new ArrayList();
		lock (m_FileList.SyncRoot)
		{
			foreach (CElement file in m_FileList)
			{
				if (!file.File.Completed && Path.GetDirectoryName(file.File.CompleteName) == folder)
				{
					arrayList.Add(file);
				}
			}
		}
		foreach (CElement item in arrayList)
		{
			m_StopFile(item);
			item.File.CloseFile();
			item.File = null;
			m_FileList.Remove(item);
		}
	}

	public void AddSource(byte[] FileHash, ref CClient client)
	{
		CElement cElement = this[FileHash];
		if (cElement != null && cElement != null && !cElement.File.Completed && cElement.SourcesList != null)
		{
			cElement.SourcesList.AddSource(client, ignoreMax: false);
		}
	}

	public void CancelFilesHashing()
	{
		if (m_EdonkeyHash != null)
		{
			m_EdonkeyHash.KillThread();
		}
	}

	private void m_StopFile(CElement Element)
	{
		if (Element != null && Element.SourcesList != null)
		{
			Element.SourcesList.Clean();
			Element.SourcesList = null;
		}
	}

	public void StopFile(byte[] FileHash)
	{
		CElement cElement = this[FileHash];
		if (cElement != null && (cElement.File.FileStatus == Protocol.FileState.Ready || cElement.File.FileStatus == Protocol.FileState.Completing))
		{
			m_StopFile(cElement);
			cElement.File.FileStatus = Protocol.FileState.Stopped;
		}
	}

	public void CompleteFile(string strFileHash)
	{
		CElement cElement = this[CKernel.StringToHash(strFileHash)];
		if (cElement != null)
		{
			m_StopFile(cElement);
			cElement.File.FileStatus = Protocol.FileState.Complete;
			CLog.Log(Constants.Log.Notify, "FIL_COMPLETED", cElement.File.FileName);
			cElement.Statistics.TimeCompleted = DateTime.Now;
			if (CKernel.Preferences.GetBool("StartNextStoppedFile"))
			{
				m_StartNextPausedFile(cElement.File.CategoryID);
			}
		}
	}

	private void m_StartNextPausedFile(uint category)
	{
		CElement cElement = null;
		lock (m_FileList.SyncRoot)
		{
			foreach (CElement file in m_FileList)
			{
				if (file.File.FileStatus != Protocol.FileState.Stopped && file.File.FileStatus != Protocol.FileState.Pause)
				{
					continue;
				}
				if (cElement == null)
				{
					cElement = file;
				}
				else if (file.File.CategoryID == category)
				{
					if (cElement.File.CategoryID != category)
					{
						cElement = file;
					}
					else if (cElement.File.DownPriority < file.File.DownPriority)
					{
						cElement = file;
					}
				}
				else if (cElement.File.CategoryID != category && cElement.File.DownPriority < file.File.DownPriority)
				{
					cElement = file;
				}
			}
		}
		if (cElement != null)
		{
			ResumeFile(CKernel.HashToString(cElement.File.FileHash));
		}
	}

	public void CloseDownloads(string strFileHash, bool stop)
	{
		if (strFileHash.Length == 0)
		{
			foreach (CElement value in Values)
			{
				if (value.SourcesList != null)
				{
					value.SourcesList.Clean();
				}
				value.SourcesList = null;
			}
			if (stop)
			{
				m_FileListThread.Abort();
			}
		}
		else
		{
			CElement element = this[CKernel.StringToHash(strFileHash)];
			m_StopFile(element);
		}
	}

	public void ResumeFile(string strFileHash)
	{
		CElement cElement = this[CKernel.StringToHash(strFileHash)];
		if (cElement == null || cElement.SourcesList != null || (cElement.File.FileStatus != Protocol.FileState.Stopped && cElement.File.FileStatus != Protocol.FileState.Pause))
		{
			return;
		}
		cElement.SourcesList = new CSourcesList(cElement);
		cElement.File.FileStatus = Protocol.FileState.Ready;
		if (cElement.Comments == null)
		{
			cElement.Comments = new CedonkeyComments(cElement);
		}
		cElement.Statistics.ResetStartTime();
		lock (CKernel.Queue.List.SyncRoot)
		{
			foreach (CClient item in CKernel.Queue.List)
			{
				if (item.UploadElement == cElement)
				{
					CKernel.ClientsList.AddClientToFile(item, cElement.File.FileHash);
				}
			}
			if (CKernel.ServersList.ActiveServer != null)
			{
				CKernel.ServersList.ActiveServer.RequestSources(cElement.File.FileHash, cElement.File.FileSize);
			}
		}
		cElement.File.CheckCompleteFile();
	}

	public void CancelFile(string strFileHash)
	{
		CElement cElement = this[CKernel.StringToHash(strFileHash)];
		if (cElement != null && cElement.File.FileStatus != Protocol.FileState.Complete)
		{
			cElement.File.FileStatus = Protocol.FileState.Stopped;
			if (cElement.SourcesList != null)
			{
				m_StopFile(cElement);
			}
			if (cElement.Comments != null)
			{
				cElement.Comments.Element = null;
			}
			cElement.Comments = null;
			cElement.File.CancelFile();
			cElement.File = null;
			m_FileList.Remove(cElement);
			cElement = null;
		}
	}

	public void SetDownloadPriority(string strFileHash, Constants.Priority priority)
	{
		CElement cElement = this[CKernel.StringToHash(strFileHash)];
		if (cElement != null && cElement.File.DownPriority != priority && cElement.File.FileStatus != Protocol.FileState.Complete)
		{
			cElement.File.DownPriority = priority;
			CKernel.ClientsList.SwapClientsToHigherPriorityFile();
		}
	}

	public void SetFileCategory(string strFileHash, string category)
	{
		CElement cElement = this[CKernel.StringToHash(strFileHash)];
		if (cElement != null)
		{
			CCategory categoryByName = CKernel.CategoriesList.GetCategoryByName(category);
			if (categoryByName != null)
			{
				cElement.File.CategoryID = categoryByName.ID;
			}
			else
			{
				cElement.File.CategoryID = 0u;
			}
		}
	}

	public void UnMarkFilesWithCategory(uint catID)
	{
		lock (m_FileList.SyncRoot)
		{
			foreach (CElement file in m_FileList)
			{
				if (file.File.CategoryID == catID)
				{
					file.File.CategoryID = 0u;
				}
			}
		}
	}

	public void CheckAllFilesForAllCategories()
	{
		lock (m_FileList.SyncRoot)
		{
			foreach (CElement file in m_FileList)
			{
				if (!file.File.Completed && file.File.CategoryID == 0)
				{
					file.File.CategoryID = CKernel.CategoriesList.GetAutoCategory(file.File.FileName);
				}
			}
		}
	}

	private void m_ProcessFiles()
	{
		float num = 0f;
		int millisecondsTimeout = 1000;
		uint num2 = 0u;
		Thread.Sleep(1000);
		while (m_FileListThread.IsAlive)
		{
			try
			{
				DateTime now = DateTime.Now;
				CKernel.ConnectionsList.CheckTimeOuts();
				if (m_OSigInterval >= 30)
				{
					CKernel.OSig("");
					m_OSigInterval = 0;
				}
				else
				{
					m_OSigInterval++;
				}
				CKernel.SourcesOld.CleanOldSources();
				num = 0f;
				num2 = 0u;
				lock (m_FileList.SyncRoot)
				{
					foreach (CElement file in m_FileList)
					{
						if (file.SourcesList != null)
						{
							file.SourcesList.Process();
						}
						if (file.SourcesList != null)
						{
							num += file.SourcesList.GetDownloadSpeed();
						}
						if (file.SourcesList != null)
						{
							num2 += (uint)file.SourcesList.Count();
						}
					}
				}
				m_GlobalDownSpeed = num;
				m_TotalSources = num2;
				m_relayAdjust--;
				if (m_relayAdjust == 0)
				{
					m_relayAdjust = 5;
					AdjustSpeed();
				}
				TimeSpan timeSpan = DateTime.Now - now;
				millisecondsTimeout = ((timeSpan.TotalMilliseconds > 1000.0) ? 1 : (1000 - (int)timeSpan.TotalMilliseconds));
			}
			catch (Exception ex)
			{
				CLog.Log(Constants.Log.Info, ex.ToString());
			}
			Thread.Sleep(millisecondsTimeout);
		}
	}

	private void AdjustSpeed()
	{
		float num = 0f;
		num = CKernel.Preferences.GetFloat("MaxDownloadRate") / (m_GlobalDownSpeed + 0.001f);
		lock (m_FileList.SyncRoot)
		{
			float num2 = CKernel.Preferences.GetFloat("MaxDownloadRate") * 1024f * 0.2f;
			foreach (CElement file in m_FileList)
			{
				if (file.SourcesList == null || !(file.SourcesList.GetDownloadSpeed() > 0f))
				{
					continue;
				}
				lock (file.SourcesList.SyncRoot())
				{
					foreach (CClient sources in file.SourcesList)
					{
						if (sources.DownloadState == Protocol.DownloadState.Downloading && sources.connection != null)
						{
							int num3 = (int)((float)sources.connection.DownloadLimit * num);
							if (num3 < 10)
							{
								num3 = 10;
							}
							if ((float)num3 > num2)
							{
								num3 = (int)num2;
							}
							if (sources.connection != null)
							{
								sources.connection.DownloadLimit = num3;
							}
						}
					}
				}
			}
		}
	}
}
